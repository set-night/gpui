use gpui::{App, AppContext, Application, Empty, PathPromptOptions, WindowOptions, WindowingModes};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{cell::Cell, path::PathBuf, rc::Rc, time::Duration};

fn open_options(label: &'static str) -> PathPromptOptions {
    PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(label.into()),
    }
}

fn run(cx: &mut App, fixture: PathBuf, x11: bool) {
    let requester = cx
        .open_window(WindowOptions::default(), |_, cx| cx.new(|_| Empty))
        .unwrap();
    let _control = cx
        .open_window(WindowOptions::default(), |_, cx| cx.new(|_| Empty))
        .unwrap();

    let directory = fixture.parent().unwrap().to_owned();
    let pending = requester
        .update(cx, |_, window, cx| {
            if x11 {
                assert!(matches!(
                    HasWindowHandle::window_handle(window).unwrap().as_raw(),
                    RawWindowHandle::Xcb(_) | RawWindowHandle::Xlib(_)
                ));
            }
            (
                cx.prompt_for_paths(open_options("E7 close")),
                cx.prompt_for_new_path(&directory, Some("close.txt")),
            )
        })
        .unwrap();
    let mut pending = Some(pending);
    let closed = Rc::new(Cell::new(false));
    let window_id = requester.window_id();
    let subscription = cx.on_window_closed({
        let closed = closed.clone();
        move |_, id| {
            if id == window_id {
                drop(pending.take().expect("the requester owns both receivers"));
                closed.set(true);
                println!("requester closed and dropped both receivers");
            }
        }
    });
    requester
        .update(cx, |_, window, _| window.remove_window())
        .unwrap();
    let open = cx.prompt_for_paths(open_options("E7 control"));
    let save = cx.prompt_for_new_path(&directory, Some("control.txt"));

    cx.spawn(async move |cx| {
        assert!(closed.get(), "GPUI did not close the requester");
        assert_eq!(open.await.unwrap().unwrap(), Some(vec![fixture.clone()]));
        assert_eq!(save.await.unwrap().unwrap(), Some(fixture));
        println!("Open and Save controls returned the fictitious path");
        cx.background_executor().timer(Duration::from_secs(2)).await;
        drop(subscription);
        cx.update(|cx| cx.quit());
    })
    .detach();
}

fn main() {
    let fixture = PathBuf::from(std::env::var_os("E7_FIXTURE").unwrap());
    let x11 = std::env::var("E7_MODE").as_deref() == Ok("x11");
    let modes = if x11 {
        WindowingModes::X11
    } else {
        WindowingModes::HEADLESS
    };
    Application::with_platform(gpui_platform_linux::linux_platform(modes))
        .run(move |cx| run(cx, fixture, x11));
}
