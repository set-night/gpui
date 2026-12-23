use std::time::{Duration, Instant};

use gpui::{
    App, TitlebarOptions, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use gpui_platform::application;

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0xf1f5f9))
            .child(
                div()
                    .id("zoom")
                    .px_4()
                    .py_2()
                    .rounded_full()
                    .bg(rgb(0x2453a6))
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .on_click(|_, window, cx| zoom("click", window, cx))
                    .child("Zoom"),
            )
    }
}

fn log_state(stage: &str, window: &Window) {
    let bounds = window.bounds();
    println!(
        "{stage} bounds=({:.1}, {:.1}, {:.1}, {:.1}) maximized={} visibility={:?}",
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height),
        window.is_maximized(),
        window.visibility(),
    );
}

fn zoom(source: &'static str, window: &Window, cx: &App) {
    log_state(&format!("{source} before"), window);
    let started = Instant::now();
    window.zoom_window();
    window
        .spawn(cx, async move |cx| {
            for elapsed_ms in [50, 250, 1000] {
                let wait = Duration::from_millis(elapsed_ms).saturating_sub(started.elapsed());
                cx.background_executor().timer(wait).await;
                let stage = format!("{source} after +{}ms", started.elapsed().as_millis());
                if cx.update(|window, _| log_state(&stage, window)).is_err() {
                    return;
                }
            }
        })
        .detach();
}

fn main() {
    const USAGE: &str = "Usage: zoomdemo [--auto-zoom-ms MILLISECONDS]";
    let args: Vec<_> = std::env::args().skip(1).collect();
    let auto_delay = match args.as_slice() {
        [] => None,
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{USAGE}");
            return;
        }
        [flag, value] if flag == "--auto-zoom-ms" => match value.parse::<u32>() {
            Ok(ms) => Some(Duration::from_millis(u64::from(ms))),
            Err(_) => {
                eprintln!("{USAGE}\nMILLISECONDS must be an unsigned 32-bit integer.");
                std::process::exit(2);
            }
        },
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };

    application().run(move |cx: &mut App| {
        if cx.compositor_name() != "X11" {
            eprintln!(
                "Zoom demo requires X11. GPUI selected {}.",
                cx.compositor_name()
            );
            cx.quit();
            return;
        }

        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(360.), px(200.)), cx)),
                titlebar: Some(TitlebarOptions {
                    title: Some("GPUI X11 Zoom Demo".into()),
                    ..Default::default()
                }),
                show: true,
                ..Default::default()
            },
            |_, cx| cx.new(|_| Demo),
        );
        cx.spawn(async move |cx| {
            let handle = match opening.await {
                Ok(handle) => handle,
                Err(error) => {
                    eprintln!("Could not open the demo window: {error:#}");
                    return;
                }
            };
            if handle
                .update(cx, |_, window, _| log_state("opened", window))
                .is_err()
            {
                return;
            }

            let opened = Instant::now();
            loop {
                match handle.update(cx, |_, window, _| {
                    if !window.is_visible() {
                        return false;
                    }
                    window.request_animation_frame();
                    log_state("visible", window);
                    true
                }) {
                    Ok(true) => break,
                    Ok(false) => {}
                    Err(_) => return,
                }
                if opened.elapsed() >= Duration::from_secs(5) {
                    eprintln!("Window did not become visible within 5 seconds.");
                    return;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(20))
                    .await;
            }

            if let Some(delay) = auto_delay {
                cx.background_executor().timer(delay).await;
                let _ = handle.update(cx, |_, window, cx| {
                    if window.is_visible() {
                        zoom("auto", window, cx);
                    } else {
                        eprintln!("Auto zoom skipped because the window is hidden.");
                    }
                });
            }
        })
        .detach();
    });
}
