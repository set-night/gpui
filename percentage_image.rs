use std::{sync::Arc, time::Duration};

use gpui::{
    App, AvailableSpace, Bounds, Div, FontWeight, ImageFrame, ObjectFit, RenderImage, Window,
    WindowBounds, WindowOptions, canvas, div, img, prelude::*, px, rgb, size,
};
use gpui_platform::application;

const WIDTH: u32 = 96;
const HEIGHT: u32 = 64;

fn swatch() -> Arc<RenderImage> {
    let colors = [
        [[0x99, 0x75, 0x23, 255], [0xbe, 0xbe, 0x73, 255]],
        [[0x64, 0x9c, 0xf5, 255], [0x58, 0x60, 0xdb, 255]],
    ];
    let mut pixels = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let row = (y / (HEIGHT / 2)) as usize;
            let column = (x / (WIDTH / 2)) as usize;
            pixels.extend_from_slice(&colors[row][column]);
        }
    }
    let frame = ImageFrame::from_bgra(WIDTH, HEIGHT, pixels, Duration::ZERO).unwrap();
    Arc::new(RenderImage::from_frames([frame]))
}

fn specimen(label: &'static str, content: impl IntoElement) -> Div {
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
        .child(content)
}

struct Demo(Arc<RenderImage>);

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let image = self.0.clone();
        let intrinsic = canvas(
            move |bounds, window, cx| {
                let mut image = img(image)
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .rounded_md()
                    .into_any_element();
                image.prepaint_as_root(bounds.origin, AvailableSpace::min_size(), window, cx);
                image
            },
            |_, mut image, window, cx| image.paint(window, cx),
        )
        .w(px(WIDTH as f32))
        .h(px(HEIGHT as f32))
        .rounded_md()
        .bg(rgb(0xe2e8f0));

        let fixed_parent = div()
            .w(px(WIDTH as f32))
            .h(px(HEIGHT as f32))
            .rounded_md()
            .bg(rgb(0xe2e8f0))
            .child(
                img(self.0.clone())
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .rounded_md(),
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
                            .child("Image sizing"),
                    )
                    .child(
                        div()
                            .text_color(rgb(0x475569))
                            .child("Both images request 100% width and height."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(specimen("Intrinsic space", intrinsic))
                    .child(specimen("Fixed parent", fixed_parent)),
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
                window.set_window_title("GPUI Image Sizing");
                window.activate_window();
                window.request_animation_frame();
                cx.new(|_| Demo(swatch()))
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
