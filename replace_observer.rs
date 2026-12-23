use gpui::{AppContext, Global, TestAppContext};
use std::{cell::RefCell, rc::Rc};

fn replacing_an_observer_keeps_the_newer_notification_pending(cx: &mut TestAppContext) {
    let source = cx.new(|_| 0);
    let calls = Rc::new(RefCell::new(Vec::new()));
    let _normalizer = cx.update(|cx| {
        let calls = calls.clone();
        cx.observe(&source, move |source, cx| {
            let value = *source.read(cx);
            calls.borrow_mut().push(("normalize", value));
            if value > 10 {
                source.update(cx, |value, cx| {
                    *value = 10;
                    cx.notify();
                });
            }
        })
    });
    let original = cx.update(|cx| {
        let calls = calls.clone();
        cx.observe(&source, move |source, cx| {
            calls.borrow_mut().push(("original", *source.read(cx)));
        })
    });

    let _replacement = cx.update(|cx| {
        source.update(cx, |value, cx| {
            *value = 11;
            cx.notify();
        });
        drop(original);
        let calls = calls.clone();
        let replacement = cx.observe(&source, move |source, cx| {
            calls.borrow_mut().push(("replacement", *source.read(cx)));
        });
        source.update(cx, |value, cx| {
            *value = 12;
            cx.notify();
        });
        replacement
    });

    println!("{:?}", calls.take());

    source.update(cx, |value, cx| {
        *value = 7;
        cx.notify();
    });
    println!("{:?}", calls.take());
}

fn replacing_a_global_observer_keeps_the_newer_notification_pending(cx: &mut TestAppContext) {
    struct Setting(i32);
    impl gpui::Global for Setting {}

    let calls = Rc::new(RefCell::new(Vec::new()));
    let _normalizer = cx.update(|cx| {
        let calls = calls.clone();
        cx.observe_global::<Setting>(move |cx| {
            let value = cx.global::<Setting>().0;
            calls.borrow_mut().push(("normalize", value));
            if value > 10 {
                cx.global_mut::<Setting>().0 = 10;
            }
        })
    });
    let original = cx.update(|cx| {
        let calls = calls.clone();
        cx.observe_global::<Setting>(move |cx| {
            calls
                .borrow_mut()
                .push(("original", cx.global::<Setting>().0));
        })
    });

    let _replacement = cx.update(|cx| {
        cx.set_global(Setting(11));
        drop(original);
        let calls = calls.clone();
        let replacement = cx.observe_global::<Setting>(move |cx| {
            calls
                .borrow_mut()
                .push(("replacement", cx.global::<Setting>().0));
        });
        cx.global_mut::<Setting>().0 = 12;
        replacement
    });

    println!("{:?}", calls.take());

    cx.update(|cx| cx.set_global(Setting(7)));
    println!("{:?}", calls.take());
}

fn main() {
    let cx = &mut TestAppContext::single();
    println!("Entity");
    replacing_an_observer_keeps_the_newer_notification_pending(cx);
    println!("Global");
    replacing_a_global_observer_keeps_the_newer_notification_pending(cx);
}
