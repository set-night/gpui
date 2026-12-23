use std::{
    cell::RefCell,
    future::Future,
    pin::pin,
    rc::Rc,
    task::{Context as PollContext, Poll, Waker},
    time::Duration,
};

use gpui::{
    App, AsyncApp, Bounds, QuitMode, Result, Task, Window, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, WindowingModes, div, point, popup::PopupOptions, prelude::*, px, rgb, size,
};

#[derive(Clone, Copy)]
enum Mode {
    Replace,
    Refuse,
    NoReplacement,
}

struct Demo(&'static str);

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0xebf3fb))
            .text_color(rgb(0x172033))
            .child(self.0)
    }
}

fn open(cx: &mut App, title: &'static str, kind: WindowKind) -> Task<Result<WindowHandle<Demo>>> {
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(360.), px(180.)), cx)),
            kind,
            ..Default::default()
        },
        move |window, cx| {
            window.set_window_title(title);
            window.activate_window();
            window.request_animation_frame();
            cx.new(|_| Demo(title))
        },
    )
}

async fn exercise(cx: &mut AsyncApp, mode: Mode) -> Result<()> {
    let original = cx
        .update(|cx| open(cx, "Original", WindowKind::Normal))
        .await?;
    let helper = cx
        .update(|cx| open(cx, "Helper", WindowKind::Normal))
        .await?;
    let refusal = Rc::new(RefCell::new(None));
    cx.update(|cx| {
        cx.on_window_closed(move |cx, id| {
            if id == original.window_id() {
                println!("original closed; closing helper");
                if let Err(error) = helper.update(cx, |_, window, _| window.remove_window()) {
                    eprintln!("could not close helper: {error:#}");
                }
            }
        })
        .detach();

        let refused_opening = refusal.clone();
        cx.on_window_closed(move |cx, id| {
            if id != helper.window_id() {
                return;
            }
            println!("helper closed; open windows={}", cx.windows().len());
            match mode {
                Mode::Replace => {
                    println!("requesting replacement");
                    let opening = open(cx, "Replacement", WindowKind::Normal);
                    cx.spawn(async move |cx| match opening.await {
                        Ok(replacement) => {
                            println!("replacement opened");
                            cx.background_executor().timer(Duration::from_secs(1)).await;
                            if let Err(error) = replacement.update(cx, |_, window, _| {
                                println!("auto-closing replacement");
                                window.remove_window();
                            }) {
                                eprintln!("could not close replacement: {error:#}");
                            }
                        }
                        Err(error) => eprintln!("could not open replacement: {error:#}"),
                    })
                    .detach();
                }
                Mode::Refuse => {
                    println!("requesting native popup");
                    let kind = WindowKind::AnchoredPopup(PopupOptions {
                        parent: original.into(),
                        anchor_rect: Bounds::new(point(px(0.), px(0.)), size(px(1.), px(1.))),
                        anchor: Default::default(),
                        gravity: Default::default(),
                        constraint_adjustment: Default::default(),
                        offset: point(px(0.), px(0.)),
                        grab: false,
                    });
                    refused_opening.replace(Some(open(cx, "Refused replacement", kind)));
                }
                Mode::NoReplacement => println!("no replacement requested"),
            }
        })
        .detach();

        cx.on_window_closed(move |_, id| {
            let name = if id == original.window_id() {
                "original"
            } else if id == helper.window_id() {
                "helper"
            } else {
                "replacement"
            };
            println!("observed close of {name}");
        })
        .detach();

        cx.on_app_quit(move |cx| {
            if let Some(opening) = refusal.take() {
                match pin!(opening).poll(&mut PollContext::from_waker(Waker::noop())) {
                    Poll::Ready(Err(error)) => println!("replacement refused: {error:#}"),
                    Poll::Ready(Ok(_)) => println!("unexpectedly opened native popup"),
                    Poll::Pending => println!("quit before the popup request completed"),
                }
            }
            println!("app quit; open windows={}", cx.windows().len());
            async {}
        })
        .detach();
    });

    println!("original and helper opened");
    cx.background_executor()
        .timer(Duration::from_millis(500))
        .await;
    original.update(cx, |_, window, _| window.remove_window())
}

fn main() {
    let mode = match std::env::args().nth(1).as_deref() {
        None => Mode::Replace,
        Some("--refuse") => Mode::Refuse,
        Some("--no-replacement") => Mode::NoReplacement,
        Some(_) => {
            eprintln!("usage: replacedemo [--refuse | --no-replacement]");
            std::process::exit(2);
        }
    };
    gpui_platform::linux(WindowingModes::X11)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            println!("backend={}", cx.compositor_name());
            cx.spawn(async move |cx| {
                if let Err(error) = exercise(cx, mode).await {
                    eprintln!("demo setup failed: {error:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
}
