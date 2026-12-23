use gpui::{AppContext as _, Bounds, Context, Entity, EntityInputHandler, ElementInputHandler, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, Styled as _, TestAppContext, UTF16Selection, Window, canvas, div};
use std::ops::Range;
#[gpui::test]
    fn native_selection_and_replacement_stop_when_the_field_moves_focus(cx: &mut TestAppContext) {
        use gpui::PlatformWindow as _;

        let window = cx.add_window(|window, cx| {
            let second = cx.new(|cx| TextTestView {
                focus_handle: cx.focus_handle(),
                text: "two".into(),
                selection: 0..3,
                marked: None,
                editable: None,
                focus_after_edit: None,
            });
            let second_focus = second.read(cx).focus_handle.clone();
            let first = cx.new(|cx| TextTestView {
                focus_handle: cx.focus_handle(),
                text: "one".into(),
                selection: 0..3,
                marked: None,
                editable: None,
                focus_after_edit: Some(second_focus),
            });
            window.focus(&first.read(cx).focus_handle.clone(), cx);
            TextFields { first, second }
        });
        let root = window.root(cx).unwrap();
        let (first, second) =
            root.read_with(cx, |root, _| (root.first.clone(), root.second.clone()));
        let mut test_window = cx.platform().window(window.into()).unwrap();
        let draw = |cx: &mut TestAppContext| {
            cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
                .unwrap();
        };

        draw(cx);
        let mut handler = test_window.take_input_handler().unwrap();
        assert_eq!(handler.selected_text_range(false).unwrap().range, 0..3);
        handler.replace_text_in_range(None, "A");
        test_window.set_input_handler(handler);

        let mut handler = test_window.take_input_handler().unwrap();
        let previous_selection = handler.selected_text_range(false);
        handler.replace_text_in_range(Some(0..1), "B");
        handler.set_selected_text_range(0..0);
        test_window.set_input_handler(handler);

        first.read_with(cx, |first, _| {
            assert_eq!(first.text, "A");
            assert_eq!(first.selection, 1..1);
        });
        assert!(previous_selection.is_none());

        draw(cx);
        let mut handler = test_window.take_input_handler().unwrap();
        assert_eq!(handler.selected_text_range(false).unwrap().range, 0..3);
        handler.set_selected_text_range(1..3);
        handler.replace_text_in_range(None, "B");
        second.read_with(cx, |second, _| {
            assert_eq!(second.text, "tB");
            assert_eq!(second.selection, 2..2);
        });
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
        editable: Option<Range<usize>>,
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
                        window.handle_input(
                            &focus_handle,
                            ElementInputHandler::new(bounds, view),
                            cx,
                        );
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

        fn text_input_editable_range(
            &mut self,
            _: &mut Window,
            _: &mut Context<Self>,
        ) -> Option<Range<usize>> {
            self.editable.clone()
        }
    }

