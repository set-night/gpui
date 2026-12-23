use gpui::{
    App, Bounds, Context, Pixels, Size, Window, WindowBackgroundAppearance, WindowBounds,
    WindowKind, WindowOptions, div,
    layer_shell::{Anchor, KeyboardInteractivity, LayerShellOptions},
    point,
    prelude::*,
    px, rgb, size,
};

const INSET: f32 = 6.0;

fn bounds_values(bounds: Bounds<Pixels>) -> [f32; 4] {
    [
        bounds.origin.x.into(),
        bounds.origin.y.into(),
        bounds.size.width.into(),
        bounds.size.height.into(),
    ]
}

struct Panel {
    last_bounds: Option<Bounds<Pixels>>,
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let bounds = window.bounds();
        if self.last_bounds != Some(bounds) {
            self.last_bounds = Some(bounds);
            let Size { width, height } = window.viewport_size();
            let [x, y, w, h] = bounds_values(bounds);
            let [wx, wy, ww, wh] = bounds_values(window.window_bounds().get_bounds());
            let [ix, iy, iw, ih] = bounds_values(window.inner_window_bounds().get_bounds());
            eprintln!(
                "PANEL {x} {y} {w} {h} {wx} {wy} {ww} {wh} {ix} {iy} {iw} {ih} {} {} {} {:?}",
                f32::from(width),
                f32::from(height),
                window.scale_factor(),
                window.window_decorations()
            );
        }

        div().size_full().p(px(INSET)).child(
            div()
                .size_full()
                .bg(rgb(0x36cc80))
                .border_4()
                .border_color(rgb(0xef4c61)),
        )
    }
}

fn main() {
    let case = std::env::args().nth(1).expect("panel case");
    let (width, height, anchor, margins) = match case.as_str() {
        "horizontal" => (
            0.0,
            58.0,
            Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
            (19.0, 31.0, 47.0, 23.0),
        ),
        "vertical" => (
            48.0,
            0.0,
            Anchor::TOP | Anchor::BOTTOM | Anchor::RIGHT,
            (61.0, 11.0, 37.0, 29.0),
        ),
        "fixed" => (
            233.0,
            72.0,
            Anchor::BOTTOM | Anchor::RIGHT,
            (27.0, 17.0, 13.0, 43.0),
        ),
        _ => panic!("unknown panel case"),
    };

    gpui_platform::application().run(move |cx: &mut App| {
        cx.open_window(
            WindowOptions {
                titlebar: None,
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(0.0), px(0.0)),
                    size(px(width), px(height)),
                ))),
                window_background: WindowBackgroundAppearance::Transparent,
                kind: WindowKind::LayerShell(LayerShellOptions {
                    namespace: format!("gpui-reconfigure-{case}"),
                    anchor,
                    margin: Some((px(margins.0), px(margins.1), px(margins.2), px(margins.3))),
                    keyboard_interactivity: KeyboardInteractivity::None,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                window.set_client_inset(px(INSET));
                cx.new(|_| Panel { last_bounds: None })
            },
        )
        .expect("open layer-shell panel");
    });
}
