use gpui::{
    App, Bounds, Div, Empty, FocusHandle, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size,
};
use gpui_platform::application;

struct DragItem;

struct Demo {
    source_focus: FocusHandle,
}

fn tile(label: &'static str) -> Div {
    div()
        .w(px(144.))
        .h(px(96.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .child(label)
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(32.))
            .bg(rgb(0xf1f5f9))
            .text_color(rgb(0x172033))
            .text_size(px(16.))
            .child(
                tile("Drag")
                    .id("source")
                    .bg(rgb(0xdbeafe))
                    .border_2()
                    .border_color(rgb(0xdbeafe))
                    .track_focus(&self.source_focus)
                    .focus_visible(|style| style.border_color(rgb(0x1e40af)))
                    .on_drag(DragItem, |_, _, _, cx| cx.new(|_| Empty)),
            )
            .child(
                tile("Drop")
                    .bg(rgb(0xe2e8f0))
                    .can_drop(|_, window, _| !window.modifiers().shift)
                    .drag_over::<DragItem>(|style, _, _, _| style.bg(rgb(0x86efac)))
                    .on_drop(|_: &DragItem, _, _| println!("drop accepted")),
            )
    }
}

fn main() {
    application().run(|cx: &mut App| {
        cx.observe_keystrokes(|event, window, _| {
            println!(
                "key={} keyboard={}",
                event.keystroke.key,
                window.last_input_was_keyboard()
            );
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(400.), px(240.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("GPUI Drag Modifiers");
                window.activate_window();
                window.request_animation_frame();
                cx.new(|cx| Demo {
                    source_focus: cx.focus_handle(),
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
