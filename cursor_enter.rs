use gpui::{
    App, Context, Render, TitlebarOptions, Window, WindowBounds, WindowOptions, div, prelude::*,
    px, rgb, size,
};

struct Demo;

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hovered = window.is_window_hovered();
        let position = window.mouse_position();
        cx.defer(move |_| {
            println!(
                "frame hovered={hovered} cached=({:.0},{:.0})",
                f32::from(position.x),
                f32::from(position.y)
            );
        });

        div()
            .id("cursor-probe")
            .size_full()
            .flex()
            .on_mouse_move(|event, _, cx| {
                let position = event.position;
                cx.defer(move |_| {
                    println!(
                        "motion=({:.0},{:.0})",
                        f32::from(position.x),
                        f32::from(position.y)
                    )
                });
            })
            .child(div().flex_1().h_full().bg(rgb(0x65a30d)).cursor_pointer())
            .child(div().flex_1().h_full().bg(rgb(0xeab308)).cursor_text())
            .child(div().flex_1().h_full().bg(rgb(0x64748b)))
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        assert_eq!(cx.compositor_name(), "X11");
        println!("backend=X11");
        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(360.), px(120.)), cx)),
                titlebar: Some(TitlebarOptions {
                    title: Some("GPUI Enter Proof".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Demo),
        );
        cx.spawn(async move |_| {
            window.await.expect("open GPUI window");
        })
        .detach();
    });
}
