use gpui::{
    App, Bounds, Div, FontWeight, HighlightStyle, StyledText, TextStyle, Window, WindowBounds,
    WindowOptions, combine_highlights, div, prelude::*, px, rgb, size,
};
use gpui_platform::application;

const TEXT: &str = "let found = 1";
const MATCH_START: usize = "let ".len();
const MATCH_END: usize = "let found".len();

fn specimen(label: &'static str, text: StyledText) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .p_3()
        .rounded_lg()
        .bg(rgb(0xffffff))
        .child(div().font_weight(FontWeight::MEDIUM).child(label))
        .child(div().text_size(px(20.)).child(text))
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let base = TextStyle {
            color: rgb(0x172033).into(),
            ..Default::default()
        };
        let faded = HighlightStyle {
            fade_out: Some(0.68),
            ..Default::default()
        };
        let matched = HighlightStyle {
            color: Some(rgb(0x1d4ed8).into()),
            font_weight: Some(FontWeight::SEMIBOLD),
            ..Default::default()
        };

        let dimmed = base.clone().highlight(faded);
        let control = StyledText::new(TEXT).with_runs(vec![
            dimmed.to_run(MATCH_START),
            dimmed
                .clone()
                .highlight(matched)
                .to_run(MATCH_END - MATCH_START),
            dimmed.to_run(TEXT.len() - MATCH_END),
        ]);
        let combined = StyledText::new(TEXT).with_default_highlights(
            &base,
            combine_highlights(
                [(0..TEXT.len(), faded)],
                [(MATCH_START..MATCH_END, matched)],
            ),
        );

        div()
            .size_full()
            .bg(rgb(0xf1f5f9))
            .text_color(rgb(0x172033))
            .text_size(px(13.))
            .p_4()
            .flex()
            .flex_col()
            .justify_center()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Overlapping highlights"),
                    )
                    .child(
                        div()
                            .text_color(rgb(0x475569))
                            .child("Fade the line, then highlight the match in blue."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(specimen("Sequential (control)", control))
                    .child(specimen("Combined", combined)),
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
                window.set_window_title("GPUI Overlapping Highlights");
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
