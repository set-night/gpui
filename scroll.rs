use gpui::{
    App, Bounds, Context, IntoElement, ListAlignment, ListState, Render, Window, WindowBounds,
    WindowOptions, div, list, prelude::*, px, rgb, size,
};
use gpui_platform::application;
struct Rows {
    state: ListState,
    step: usize,
}
impl Render for Rows {
    fn render(&mut self, win: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        eprintln!("render {}", self.step);
        if self.step == 1 {
            self.state.scroll_to_end();
            self.state.scroll_by(px(-30.));
        }
        let st = self.state.clone();
        let step = self.step;
        self.step += 1;
        let entity = cx.entity();
        if step < 2 {
            win.on_next_frame(move |_, cx| {
                println!("frame {step}: {:?}", st.logical_scroll_top());
                entity.update(cx, |_, cx| cx.notify());
            });
        }
        let rows = list(self.state.clone(), |ix, _, _| {
            div()
                .flex()
                .items_center()
                .h(px(20.))
                .w_full()
                .pl_2()
                .bg(rgb(if ix % 2 == 0 { 0xe2edf8 } else { 0xf5f9ff }))
                .child(format!("Row {ix}"))
                .into_any_element()
        });
        div()
            .bg(rgb(0xffffff))
            .size_full()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child("Scroll up 30 px from the end")
            .child(rows.h(px(100.)).w_full())
    }
}
fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(340.), px(180.)), cx);
        eprintln!("Starting");
        let task = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |win, cx| {
                win.set_window_title("GPUI Scroll");
                win.activate_window();
                win.request_animation_frame();
                eprintln!("mapped {:?}", win.is_visible());
                cx.new(|_| Rows {
                    state: ListState::new(10, ListAlignment::Top, px(200.)),
                    step: 0,
                })
            },
        );
        cx.spawn(async move |_| match task.await {
            Ok(_) => eprintln!("Opened"),
            Err(e) => eprintln!("error {e:?}"),
        })
        .detach();
        cx.activate(true);
    });
}
