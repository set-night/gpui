use gpui::prelude::*;
use gpui::{
    App, BackdropEffect, Bounds, Context, EffectBinding, EffectFormat, EffectShader, EffectStep,
    EffectTarget, EffectTexture, IntoElement, Render, Styled, Window, WindowBounds, WindowOptions,
    canvas, fill, point, px, rgb, size, test_effects,
};
use std::rc::Rc;

const BLUR: EffectShader = EffectShader {
    label: "pool_window_blur",
    source: "
        @group(0) @binding(0) var input_image: texture_2d<f32>;
        @group(0) @binding(1) var output_image: texture_storage_2d<rgba16float, write>;
        fn pass_at(p: vec2<i32>, d: vec2<i32>) {
            let hi = vec2<i32>(textureDimensions(input_image)) - vec2<i32>(1);
            let a = textureLoad(input_image, max(p - d, vec2<i32>(0)), 0);
            let b = textureLoad(input_image, p, 0);
            let c = textureLoad(input_image, min(p + d, hi), 0);
            textureStore(output_image, p, (a + 2.0 * b + c) * 0.25);
        }
        @compute @workgroup_size(8, 8)
        fn horizontal(@builtin(global_invocation_id) id: vec3<u32>) {
            pass_at(vec2<i32>(id.xy), vec2<i32>(1, 0));
        }
        @compute @workgroup_size(8, 8)
        fn vertical(@builtin(global_invocation_id) id: vec3<u32>) {
            pass_at(vec2<i32>(id.xy), vec2<i32>(0, 1));
        }
    ",
    half_source: None,
};

fn blur(size: [u32; 2]) -> BackdropEffect {
    let [w, h] = size;
    let mut effect = test_effects::channel_rotation([0., 0., w as f32, h as f32], size);
    let mut draw = effect.steps.pop().unwrap();
    let EffectStep::Draw { bindings, .. } = &mut draw else {
        unreachable!()
    };
    bindings[1] = EffectBinding::Texture(1);
    let compute = |entry, source, index| EffectStep::Compute {
        shader: BLUR,
        entry,
        bindings: vec![source, EffectBinding::Target],
        target: EffectTarget::Texture { index, mip: 0 },
        workgroups: size.map(|v| v.div_ceil(8)),
    };
    effect.textures = vec![
        EffectTexture {
            size,
            format: EffectFormat::Rgba16Float,
            mip_levels: 1
        };
        2
    ];
    effect.steps = vec![
        compute("horizontal", EffectBinding::Frame, 0),
        compute("vertical", EffectBinding::Texture(0), 1),
        draw,
    ];
    effect
}

struct Probe {
    frames: std::vec::IntoIter<u8>,
    active: bool,
    following: std::collections::VecDeque<String>,
    extent: [u32; 2],
    effect: Rc<BackdropEffect>,
}

impl Render for Probe {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some(kind) = self.frames.next() {
            self.active = kind == b'e';
            if self.frames.len() == 0 {
                let extent = self.extent;
                let next = std::mem::take(&mut self.following);
                window.on_next_frame(move |_, cx| {
                    if next.is_empty() {
                        cx.defer(|cx| {
                            for handle in cx.windows() {
                                handle
                                    .update(cx, |_, window, _| window.remove_window())
                                    .unwrap();
                            }
                        });
                    } else {
                        display(cx, extent, next);
                    }
                });
            } else {
                window.request_animation_frame();
            }
        }
        let active = self.active;
        let effect = self.effect.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                window.paint_quad(fill(bounds, rgb(0xffffff)));
                window.paint_quad(fill(
                    Bounds::new(
                        bounds.origin,
                        size(bounds.size.width / 2., bounds.size.height),
                    ),
                    rgb(0x000000),
                ));
                if active {
                    assert!(window.supports_backdrop_effects());
                    window.paint_backdrop_effect(effect);
                }
            },
        )
        .size_full()
    }
}

fn display(cx: &mut App, [w, h]: [u32; 2], mut following: std::collections::VecDeque<String>) {
    let frames = following.pop_front().unwrap().into_bytes().into_iter();
    let bounds = Bounds::new(point(px(0.), px(0.)), size(px(w as f32), px(h as f32)));
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            ..Default::default()
        },
        move |window, cx| {
            eprintln!("GPU {:?}", window.gpu_specs());
            assert_eq!(window.scale_factor(), 1.);
            cx.new(|_| Probe {
                frames,
                active: false,
                following,
                extent: [w, h],
                effect: Rc::new(blur([w, h])),
            })
        },
    )
    .detach_and_log_err(cx);
    cx.activate(true);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let w: u32 = args.next().unwrap().parse().unwrap();
    let h: u32 = args.next().unwrap().parse().unwrap();
    let sequences = args.collect();
    assert!(!cfg!(debug_assertions));
    gpui_platform::application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        display(cx, [w, h], sequences);
    });
}
