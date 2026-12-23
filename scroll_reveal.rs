use gpui::{
    App, Bounds, Div, FontWeight, ScrollHandle, Window, WindowBounds, WindowOptions, div, point,
    prelude::*, px, rgb, size,
};
use gpui_platform::application;

struct Demo {
    handles: [ScrollHandle; 3],
    footer: bool,
    step: usize,
}

fn row(label: &'static str, height: f32, color: u32) -> Div {
    div()
        .flex_none()
        .w_full()
        .h(px(height))
        .flex()
        .items_center()
        .pl_2()
        .bg(rgb(color))
        .child(label)
}

fn column(
    title: &'static str,
    height: f32,
    handle: &ScrollHandle,
    footer: bool,
    finished: bool,
) -> Div {
    let notes = div()
        .flex_none()
        .w_full()
        .h(px(200.))
        .flex()
        .flex_col()
        .child(row("Overview", 40., 0xdbeafe))
        .child(row("New features", 40., 0xeff6ff))
        .child(row("Improvements", 40., 0xf1f5f9))
        .child(row("Fixes", 40., 0xdcfce7))
        .child(row("End of notes", 40., 0xbbf7d0));

    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .child(
            div()
                .id(title)
                .h(px(height))
                .flex_none()
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .track_scroll(handle)
                .child(row("Contents", 20., 0xe2e8f0))
                .child(notes)
                .when(footer, |view| {
                    view.child(row("Next release", 20., 0xe2e8f0))
                }),
        )
        .when(finished, |view| {
            view.child(
                div()
                    .text_color(rgb(0x475569))
                    .child(format!("Offset {}", handle.offset().y)),
            )
        })
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let step = self.step;
        let finished = step == 5;
        let height = if step == 0 || step == 3 { 40. } else { 100. };
        if !finished {
            let view = cx.weak_entity();
            window.on_next_frame(move |window, cx| {
                let _ = view.update(cx, |demo, cx| {
                    if demo.step != step {
                        return;
                    }
                    let [resize_only, bottom, top] = &demo.handles;
                    for (side, handle) in [
                        ("resize-only", resize_only),
                        ("bottom", bottom),
                        ("top", top),
                    ] {
                        eprintln!(
                            "frame {step} window={:?} {side} height={} offset={} max={}",
                            window.viewport_size(),
                            handle.bounds().size.height,
                            handle.offset().y,
                            handle.max_offset().y
                        );
                    }
                    match step {
                        0 | 1 | 3 => {
                            top.scroll_to_item(1);
                            bottom.scroll_to_item(1);
                        }
                        2 => {
                            top.set_offset(point(px(0.), px(0.)));
                            bottom.scroll_to_bottom();
                            resize_only.scroll_to_bottom();
                        }
                        _ => {}
                    }
                    demo.step += 1;
                    cx.notify();
                });
            });
        }

        div()
            .size_full()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x172033))
            .text_size(px(13.))
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Release notes"),
            )
            .child("Reveal the same section as the view grows 40 → 100 px.")
            .child(
                div().flex().gap_3().children(
                    ["Resize only", "From bottom", "From top"]
                        .into_iter()
                        .zip(&self.handles)
                        .map(|(title, handle)| {
                            column(title, height, handle, self.footer, finished)
                        }),
                ),
            )
    }
}

fn main() {
    let footer = std::env::args().any(|argument| argument == "--footer");
    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(400.), px(240.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("GPUI Scroll Reveal");
                window.activate_window();
                window.request_animation_frame();
                let handles: [_; 3] = std::array::from_fn(|_| ScrollHandle::new());
                handles[0].scroll_to_bottom();
                handles[1].scroll_to_bottom();
                cx.new(|_| Demo {
                    handles,
                    footer,
                    step: 0,
                })
            },
        );
        cx.spawn(async move |_| {
            if let Err(error) = opening.await {
                eprintln!("Could not open the demo window: {error:#}");
            }
        })
        .detach();
        cx.activate(true);
    });
}
