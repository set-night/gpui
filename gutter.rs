use gpui::{
    App, Bounds, ContainerQuery, Div, FontWeight, Overflow, SharedString, Window, WindowBounds,
    WindowOptions, container_query, div, prelude::*, px, rgb, size,
};
use gpui_platform::application;

const BREAKPOINT: f32 = 312.;
const GUTTER: f32 = 18.;

fn card(label: impl Into<SharedString>, color: u32) -> Div {
    let label: SharedString = label.into();
    div()
        .h(px(18.))
        .flex_none()
        .flex()
        .items_center()
        .px(px(8.))
        .rounded_md()
        .bg(rgb(color))
        .text_color(rgb(0xffffff))
        .text_size(px(11.))
        .line_height(px(14.))
        .child(label)
}

fn responsive_cards() -> ContainerQuery {
    container_query(|available, _, _| {
        let width = f32::from(available.width);
        let cards = div().size_full().gap(px(8.));
        let cards = if width < BREAKPOINT {
            cards.flex().flex_col()
        } else {
            cards.grid().grid_cols(2)
        };
        cards
            .child(card(format!("A  ·  {width:.1} px"), 0x294f8f))
            .child(card("B", 0x17675f))
    })
    .size_auto()
}

fn panel<E: Styled>(element: E) -> E {
    element
        .m(px(3.))
        .p(px(8.))
        .border_2()
        .border_color(rgb(0x8190a8))
        .bg(rgb(0xf1f5f9))
        .scrollbar_width(px(GUTTER))
}

fn specimen(label: &'static str, element: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .pl(px(4.))
                .font_weight(FontWeight::MEDIUM)
                .child(label),
        )
        .child(
            div()
                .w_full()
                .h(px(80.))
                .grid()
                .grid_cols(1)
                .grid_rows(1)
                .p(px(4.))
                .rounded_lg()
                .bg(rgb(0xffffff))
                .child(element),
        )
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut direct = panel(responsive_cards());
        direct.style().overflow.y = Some(Overflow::Scroll);

        let control = panel(div().grid().grid_cols(1).grid_rows(1))
            .id("scrolling-control")
            .overflow_y_scroll()
            .child(responsive_cards());

        div()
            .size_full()
            .bg(rgb(0xe7edf5))
            .text_color(rgb(0x172033))
            .text_size(px(12.))
            .line_height(px(16.))
            .px(px(19.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(366.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .pl(px(4.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .line_height(px(22.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Scrollbar gutter"),
                            )
                            .child(
                                div()
                                    .text_color(rgb(0x475569))
                                    .child("Two columns from 312 px"),
                            ),
                    )
                    .child(specimen("18 px gutter on the query", direct))
                    .child(specimen(
                        "Control · 18 px gutter on a scrolling div",
                        control,
                    )),
            )
    }
}

fn main() {
    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(400.), px(240.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("GPUI Container Query");
                window.activate_window();
                window.request_animation_frame();
                cx.new(|_| Demo)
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
