use gpui::{
    App, Bounds, Entity, StyleRefinement, Subscription, Window, WindowAppearance, WindowBounds,
    WindowOptions, div, prelude::*, px, rgb, size,
};
use gpui_platform::application;

struct ThemePanel;

impl Render for ThemePanel {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let appearance = window.appearance();
        let (background, foreground, label) = match appearance {
            WindowAppearance::Light | WindowAppearance::VibrantLight => {
                (0xffffff, 0x000000, "Light")
            }
            WindowAppearance::Dark | WindowAppearance::VibrantDark => (0x000000, 0xffffff, "Dark"),
        };
        println!("render {appearance:?}");
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(background))
            .text_color(rgb(foreground))
            .child(label)
    }
}

struct Demo {
    panel: Entity<ThemePanel>,
    _appearance: Subscription,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            self.panel
                .clone()
                .cached(StyleRefinement::default().size_full()),
        )
    }
}

fn main() {
    let notify_root = std::env::args().skip(1).any(|arg| arg == "--notify-root");
    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(400.), px(240.)), cx);
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("GPUI Theme Demo");
                cx.new(|cx| {
                    let panel = cx.new(|_| ThemePanel);
                    let appearance = cx.observe_window_appearance(window, move |_, window, cx| {
                        println!("appearance {:?}", window.appearance());
                        if notify_root {
                            cx.notify();
                        }
                    });
                    Demo {
                        panel,
                        _appearance: appearance,
                    }
                })
            },
        );
        cx.spawn(async move |cx| {
            if let Err(error) = opening.await {
                eprintln!("Could not open the demo window: {error:#}");
                let _ = cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}
