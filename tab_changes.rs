use gpui::{
    Context, FocusHandle, InteractiveElement as _, IntoElement, Keystroke, ParentElement as _,
    Render, TestAppContext, VisualTestContext, Window, div,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

struct Change {
    handle: FocusHandle,
    tab_stop: bool,
    tab_index: isize,
    draw_between: bool,
}

#[derive(Default)]
struct Probe {
    changes: RefCell<Vec<Change>>,
    frames: Cell<usize>,
    frame_at_key: Cell<usize>,
    frames_in_handler: Cell<usize>,
}

struct Form {
    first: FocusHandle,
    middle: Option<FocusHandle>,
    last: FocusHandle,
    probe: Rc<Probe>,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let probe = self.probe.clone();
        probe.frames.set(probe.frames.get() + 1);
        let form = div()
            .track_focus(&self.first)
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key != "tab" {
                    return;
                }
                let frames_before = probe.frames.get();
                probe.frame_at_key.set(frames_before);
                for change in probe.changes.take() {
                    let handle = change.handle.tab_stop(change.tab_stop);
                    if change.draw_between {
                        window.draw(cx).clear(cx);
                        assert_eq!(probe.frames.get(), frames_before + 1);
                    }
                    drop(handle.tab_index(change.tab_index));
                }
                if event.keystroke.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                probe
                    .frames_in_handler
                    .set(probe.frames.get() - frames_before);
                cx.stop_propagation();
            });
        let form = match &self.middle {
            Some(middle) => form.child(div().track_focus(middle)),
            None => form,
        };
        form.child(div().track_focus(&self.last))
    }
}

struct TestWindow {
    cx: VisualTestContext,
    view: gpui::Entity<Form>,
    probe: Rc<Probe>,
    stops: [FocusHandle; 3],
}

impl TestWindow {
    fn open(cx: &mut TestAppContext) -> Self {
        let probe = Rc::new(Probe::default());
        let (view, cx) = cx.add_window_view(|window, cx| {
            let first = cx.focus_handle().tab_stop(true);
            let middle = cx.focus_handle().tab_stop(true).tab_index(10);
            let last = cx.focus_handle().tab_stop(true).tab_index(20);
            window.activate_window();
            window.focus(&first, cx);
            Form {
                first,
                middle: Some(middle),
                last,
                probe: probe.clone(),
            }
        });
        let stops = cx.update(|_, cx| {
            let form = view.read(cx);
            [
                form.first.clone(),
                form.middle.as_ref().unwrap().clone(),
                form.last.clone(),
            ]
        });
        Self {
            cx: cx.clone(),
            view,
            probe,
            stops,
        }
    }

    fn reset(&mut self) {
        self.cx.update(|window, cx| {
            window.focus(&self.stops[0], cx);
            window.draw(cx).clear(cx);
        });
    }

    fn change(&self, tab_stop: bool, tab_index: isize, draw_between: bool) -> Change {
        Change {
            handle: self.stops[1].clone(),
            tab_stop,
            tab_index,
            draw_between,
        }
    }

    fn tab(&mut self, label: &str, key: &'static str, changes: Vec<Change>) -> usize {
        self.probe.changes.replace(changes);
        let focus = self.cx.update(|window, cx| {
            assert!(
                window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx),
                "{label}"
            );
            window.focused(cx).unwrap()
        });
        assert!(self.probe.changes.borrow().is_empty(), "{label}");
        let stop = self
            .stops
            .iter()
            .position(|handle| *handle == focus)
            .unwrap();
        let frames = self.probe.frames_in_handler.get();
        println!(
            "{label}: {}, frames_in_handler={frames}",
            ["first", "middle", "last"][stop]
        );
        stop
    }
}

fn main() {
    let base = match std::env::args().nth(1).as_deref() {
        Some("base") => true,
        Some("fixed") => false,
        _ => panic!("usage: demo base|fixed"),
    };
    let mut cx = TestAppContext::single();
    cx.disable_accessibility();
    let mut a = TestWindow::open(&mut cx);
    let mut b = TestWindow::open(&mut cx);
    assert_ne!(a.stops[0], b.stops[0]);
    assert_eq!(a.tab("A control", "tab", vec![]), 1);
    assert_eq!(b.tab("B control", "tab", vec![]), 1);

    a.reset();
    b.reset();
    let b_frame = b.probe.frames.get();
    let observed = a.tab(
        "A disable and move both windows' middle stops",
        "tab",
        vec![a.change(false, 30, false), b.change(false, 30, false)],
    );
    assert_eq!(observed, if base { 1 } else { 2 });
    assert_eq!(a.probe.frames_in_handler.get(), 0);
    let observed = b.tab("B sees its own pending change", "tab", vec![]);
    assert_eq!(observed, if base { 1 } else { 2 });
    assert_eq!(
        b.probe.frame_at_key.get(),
        b_frame,
        "B redrew before navigation"
    );

    for draw_between in [false, true] {
        drop(a.stops[1].clone().tab_stop(false).tab_index(10));
        a.reset();
        let label = if draw_between {
            "A enable, draw new frame, then move before first"
        } else {
            "A enable and move before first in one key handler"
        };
        let observed = a.tab(label, "shift-tab", vec![a.change(true, -10, draw_between)]);
        assert_eq!(observed, if base { 2 } else { 1 });
        assert_eq!(a.probe.frames_in_handler.get(), usize::from(draw_between));
    }

    a.reset();
    assert_eq!(
        a.tab(
            "A sees both settings after a complete redraw",
            "shift-tab",
            vec![]
        ),
        1
    );

    drop(b.stops[1].clone().tab_stop(true).tab_index(10));
    b.reset();
    a.view.update(&mut a.cx, |form, cx| {
        form.middle = None;
        cx.notify();
    });
    a.reset();
    assert_eq!(
        a.tab(
            "A detached middle stays out",
            "tab",
            vec![a.change(true, 1, false)]
        ),
        2
    );
    assert_eq!(b.tab("B still reaches its middle", "tab", vec![]), 1);

    let [_, detached, _] = a.stops;
    let weak = detached.downgrade();
    drop(detached);
    cx.update(|_| {});
    assert!(weak.upgrade().is_none(), "detached handle was retained");
    println!("A detached handle released");
}
