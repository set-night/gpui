use std::{
    fs,
    process::{self, Command},
};

#[cfg(feature = "k49-count")]
use std::path::Path;

use anyhow::{Context, Result};
use gpui::{
    BorderStyle, Bounds, ContentMask, Corners, DevicePixels, Edges, Hsla, PaintedPath, PathBuilder,
    Quad, Scene, Size, point, px, rgb, size,
};
use gpui_renderer_wgpu::WgpuHeadlessRenderer;

fn viewport(width: i32, height: i32) -> Size<DevicePixels> {
    size(DevicePixels(width), DevicePixels(height))
}

fn damage(x: i32, y: i32, width: i32, height: i32) -> Bounds<DevicePixels> {
    Bounds::new(
        point(DevicePixels(x), DevicePixels(y)),
        viewport(width, height),
    )
}

fn scene(quad_count: usize, paths: bool, color: Hsla, width: usize) -> Result<Scene> {
    let mut scene = Scene::default();
    for index in 0..quad_count {
        let x = ((index % width) * 8) as f32;
        let y = ((index / width) * 6) as f32;
        let bounds = Bounds::new(point(x.into(), y.into()), size(8.0.into(), 6.0.into()));
        let mask = Bounds::new(
            point((x + 1.).into(), y.into()),
            size(6.0.into(), 5.0.into()),
        );
        scene.insert_primitive(Quad {
            bounds,
            content_mask: ContentMask { bounds: mask },
            order: 0,
            corner_curve: Default::default(),
            border_style: BorderStyle::Solid,
            background: color.into(),
            border_color: color,
            corner_radii: if index % 2 == 0 {
                Corners::default()
            } else {
                Corners::all(2.0.into())
            },
            border_widths: Edges::default(),
        });
    }
    if paths {
        for x in [4., 44.] {
            let mut builder = PathBuilder::fill();
            builder.move_to(point(px(x), px(4.)));
            builder.line_to(point(px(x + 12.), px(3.)));
            builder.line_to(point(px(x + 7.), px(18.)));
            builder.close();
            scene.insert_primitive(PaintedPath::new(
                builder.build()?,
                1.,
                ContentMask {
                    bounds: Bounds::new(point(px(x + 2.), px(2.)), size(px(10.), px(16.))),
                },
                rgb(0x2a66ec).into(),
            ));
        }
    }
    scene.finish();
    Ok(scene)
}

fn thread_cpu_ns() -> Result<u64> {
    fs::read_to_string("/proc/thread-self/schedstat")?
        .split_whitespace()
        .next()
        .context("missing thread CPU time")?
        .parse()
        .map_err(Into::into)
}

fn timing() -> Result<()> {
    let red = rgb(0xd73753).into();
    let green = rgb(0x398d5e).into();
    let compact = [scene(8, false, red, 8)?, scene(8, false, green, 8)?];
    let busy = [scene(384, true, red, 32)?, scene(384, true, green, 32)?];
    let different = [scene(8, false, red, 8)?, scene(16, false, green, 8)?];
    let mut renderer = WgpuHeadlessRenderer::new()?;
    renderer.k49_assert_lavapipe();
    renderer.render_scene_damaged(&compact[0], viewport(64, 24), None)?;
    renderer.k49_wait()?;
    let cpu = std::env::var("K49_RENDER_CPU")?;
    let pin = Command::new("taskset")
        .args(["-pc", &cpu, &process::id().to_string()])
        .output()?;
    anyhow::ensure!(
        pin.status.success(),
        "taskset: {}",
        String::from_utf8_lossy(&pin.stderr)
    );
    print!("{}", String::from_utf8_lossy(&pin.stdout));
    for (label, scenes, area, clip) in [
        ("stable_small", &compact, viewport(64, 24), None),
        (
            "stable_clip_paths",
            &busy,
            viewport(256, 96),
            Some(damage(0, 0, 64, 36)),
        ),
        ("alternating_globals", &different, viewport(64, 24), None),
    ] {
        renderer.render_scene_damaged(&scenes[0], area, None)?;
        for trial in 0..64 {
            let modes = if trial % 2 == 0 {
                [false, true]
            } else {
                [true, false]
            };
            for reuse in modes {
                renderer.k49_set_reuse(reuse);
                for frame in 0..8 {
                    renderer.render_scene_damaged(&scenes[frame % 2], area, clip)?;
                }
                renderer.k49_wait()?;
                let mut elapsed = 0;
                for _ in 0..8 {
                    let start = thread_cpu_ns()?;
                    for frame in 0..32 {
                        renderer.render_scene_damaged(&scenes[frame % 2], area, clip)?;
                    }
                    elapsed += thread_cpu_ns()? - start;
                    renderer.k49_wait()?;
                }
                println!("paired {label} {trial} {reuse} 256 {elapsed}");
            }
        }
    }
    Ok(())
}

#[cfg(feature = "k49-count")]
fn verify(dir: &Path) -> Result<()> {
    let red = rgb(0xd73753).into();
    let green = rgb(0x398d5e).into();
    let compact = scene(8, false, red, 8)?;
    let recolored = scene(8, false, green, 8)?;
    let crowded = scene(24, false, green, 8)?;
    let transparent = Scene::default();
    let paths = scene(24, true, red, 8)?;
    let changed_paths = scene(24, true, green, 8)?;
    let first = viewport(64, 24);
    let second = viewport(80, 32);
    let left = Some(damage(0, 0, 32, 24));
    let right = Some(damage(32, 0, 32, 24));
    let mut renderer = WgpuHeadlessRenderer::new()?;
    renderer.k49_assert_lavapipe();
    fs::create_dir_all(dir)?;
    let mut images = Vec::new();
    let frames = [
        ("01-initial", &compact, first, None),
        ("02-repeat", &compact, first, None),
        ("03-colors", &recolored, first, None),
        ("04-more-quads", &crowded, first, None),
        ("05-resized", &crowded, second, None),
        ("06-empty", &transparent, second, None),
        ("07-paths", &paths, second, None),
        ("08-left-scissor", &changed_paths, second, left),
        ("09-left-repeat", &changed_paths, second, left),
        ("10-right-scissor", &changed_paths, second, right),
        ("11-full", &changed_paths, second, None),
        ("12-original-size", &compact, first, None),
    ];
    for (name, scene, area, clip) in frames {
        let before = renderer.k49_writes();
        renderer.render_scene_damaged(scene, area, clip)?;
        let image = renderer.k49_read_image()?;
        let step_writes = renderer.k49_writes() - before;
        println!("writes {name} {step_writes}");
        assert_eq!(
            image.as_bytes().len(),
            (area.width.0 * area.height.0 * 4) as usize
        );
        fs::write(dir.join(format!("{name}.bgra")), image.as_bytes())?;
        images.push(image);
    }
    assert!(images[0] == images[1]);
    assert!(images[0] != images[2]);
    assert!(images[2] != images[3]);
    assert!(images[4] != images[5]);
    assert!(images[6] != images[7]);
    assert!(images[7] == images[8]);
    assert!(images[7] != images[9]);
    assert!(images[9] == images[10]);
    assert!(images[11] == images[0]);
    let before = renderer.k49_writes();
    let stable_frames = 256;
    for _ in 0..stable_frames {
        renderer.render_scene_damaged(&compact, first, None)?;
    }
    renderer.k49_wait()?;
    println!(
        "warm_writes {stable_frames} {}",
        renderer.k49_writes() - before
    );
    let mut fresh = WgpuHeadlessRenderer::new()?;
    let before = fresh.k49_writes();
    fresh.render_scene_damaged(&compact, first, None)?;
    assert!(fresh.k49_read_image()? == images[0]);
    println!("first_write_fresh_renderer {}", fresh.k49_writes() - before);
    Ok(())
}

fn main() -> Result<()> {
    if let Some(dir) = std::env::args_os().nth(1) {
        #[cfg(feature = "k49-count")]
        return verify(Path::new(&dir));
        #[cfg(not(feature = "k49-count"))]
        anyhow::bail!("verification requires k49-count: {dir:?}");
    }
    timing()
}
