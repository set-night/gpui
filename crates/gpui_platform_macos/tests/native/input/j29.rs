use crate::{desktop::window_options, macos::native_view, test};
use futures::channel::oneshot;
use gpui::{
    AppContext as _, AsyncApp, Bounds, Context, ElementInputHandler, Entity, EntityInputHandler,
    FocusHandle, Pixels, UTF16Selection, Window, canvas, div, prelude::*,
};
use objc2::msg_send;
use objc2_foundation::{NSNotFound, NSRange, NSString};
use std::ops::Range;

#[test]
async fn j29_appkit_plain_insert_follows_focus_on_next_frame(cx: &mut AsyncApp) {
    let options = gpui::WindowOptions {
        show: true,
        ..window_options()
    };
    let handle = cx
        .open_window(options, |window, cx| {
            let second = cx.new(|cx| TextTestView {
                focus_handle: cx.focus_handle(),
                text: "two".into(),
                selection: 0..3,
                marked: None,
                focus_after_edit: None,
            });
            let second_focus = second.read(cx).focus_handle.clone();
            let first = cx.new(|cx| TextTestView {
                focus_handle: cx.focus_handle(),
                text: "one".into(),
                selection: 0..3,
                marked: None,
                focus_after_edit: Some(second_focus),
            });
            window.focus(&first.read(cx).focus_handle.clone(), cx);
            cx.new(|_| TextFields { first, second })
        })
        .await
        .unwrap();

    let view = handle
        .update(cx, |_, window, _| native_view(window))
        .unwrap();
    let native = view
        .window()
        .expect("the AppKit view is in the test window");
    println!("J29 AppKit window={}", native.windowNumber());
    let first_text = NSString::from_str("A");
    let second_text = NSString::from_str("B");
    let current = NSRange::new(NSNotFound as usize, 0);

    // SAFETY: The live test window's retained view implements NSTextInputClient.
    // The strings live through these synchronous main-thread messages.
    let (initial, stale, after) = unsafe {
        let initial: NSRange = msg_send![&*view, selectedRange];
        let _: () = msg_send![&*view, insertText: &*first_text, replacementRange: current];
        let stale: NSRange = msg_send![&*view, selectedRange];
        let _: () =
            msg_send![&*view, insertText: &*second_text, replacementRange: NSRange::new(0, 1)];
        let after: NSRange = msg_send![&*view, selectedRange];
        (initial, stale, after)
    };

    let (frame_ready, frame) = oneshot::channel();
    let (first_before_frame, second_before_frame, second_focused) = handle
        .update(cx, |fields, window, cx| {
            let first = fields.first.read(cx);
            let second = fields.second.read(cx);
            let snapshot = (
                (first.text.clone(), first.selection.clone()),
                (second.text.clone(), second.selection.clone()),
                second.focus_handle.is_focused(window),
            );
            window.on_next_frame(move |_, _| {
                let _ = frame_ready.send(());
            });
            snapshot
        })
        .unwrap();
    println!(
        "J29 before next frame: initial={initial:?} stale={stale:?} after={after:?} first={first_before_frame:?} second={second_before_frame:?} second_focused={second_focused}"
    );
    assert_eq!(initial, NSRange::new(0, 3));
    assert!(second_focused);
    assert_eq!(second_before_frame, ("two".into(), 0..3));

    frame.await.expect("next AppKit frame callback");
    // SAFETY: Same retained NSTextInputClient and live NSString as above.
    let (new_selection, new_caret) = unsafe {
        let new_selection: NSRange = msg_send![&*view, selectedRange];
        let _: () =
            msg_send![&*view, insertText: &*second_text, replacementRange: NSRange::new(1, 2)];
        let new_caret: NSRange = msg_send![&*view, selectedRange];
        (new_selection, new_caret)
    };
    let (first_final, second_final) = handle
        .update(cx, |fields, _, cx| {
            let first = fields.first.read(cx);
            let second = fields.second.read(cx);
            (
                (first.text.clone(), first.selection.clone()),
                (second.text.clone(), second.selection.clone()),
            )
        })
        .unwrap();
    println!(
        "J29 after next frame: selected={new_selection:?} caret={new_caret:?} first={first_final:?} second={second_final:?}"
    );
    assert_eq!(new_selection, NSRange::new(0, 3));
    assert_eq!(new_caret, NSRange::new(2, 0));
    assert_eq!(second_final, ("tB".into(), 2..2));
    assert_eq!(
        first_before_frame,
        ("A".into(), 1..1),
        "J29 stale handler accepted ordinary insertion"
    );
    assert_eq!(first_final, first_before_frame);
    assert_eq!(stale, current);
    assert_eq!(after, current);
    println!("J29 AppKit ordinary insertion verified");
}

struct TextFields {
    first: Entity<TextTestView>,
    second: Entity<TextTestView>,
}

impl Render for TextFields {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .child(self.first.clone())
            .child(self.second.clone())
    }
}

struct TextTestView {
    focus_handle: FocusHandle,
    text: String,
    selection: Range<usize>,
    marked: Option<Range<usize>>,
    focus_after_edit: Option<FocusHandle>,
}

impl TextTestView {
    fn slice(&self, range: Range<usize>) -> String {
        let units: Vec<u16> = self.text.encode_utf16().collect();
        String::from_utf16_lossy(&units[range])
    }
}

impl Render for TextTestView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let focus_handle = self.focus_handle.clone();
        div().size_full().track_focus(&self.focus_handle).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    window.handle_input(&focus_handle, ElementInputHandler::new(bounds, view), cx);
                },
            )
            .size_full(),
        )
    }
}

impl EntityInputHandler for TextTestView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        Some(self.slice(range))
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.selection.clone(),
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone()
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.unwrap_or(self.selection.clone());
        let length = self.text.encode_utf16().count();
        self.text = [
            self.slice(0..range.start).as_str(),
            text,
            self.slice(range.end..length).as_str(),
        ]
        .concat();
        let caret = range.start + text.encode_utf16().count();
        self.selection = caret..caret;
        self.marked = None;
        if let Some(focus) = self.focus_after_edit.take() {
            window.focus(&focus, cx);
        }
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.selection = range;
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        _: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        None
    }

    fn character_index_for_point(
        &mut self,
        _: gpui::Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }
}
