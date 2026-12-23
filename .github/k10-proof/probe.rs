use std::{cell::RefCell, rc::Rc, sync::Arc, time::Duration};

use gpui::{
    AnyWindowHandle, BenchAppContext, BenchMeasurement, BenchReport, Context, FocusHandle,
    InteractiveElement as _, IntoElement, KeyBinding, KeyDownEvent, KeyUpEvent, Keystroke,
    NoopTextSystem, PlatformInput, Render, Styled as _, Window, actions, bench_platform, div,
    private::criterion::Criterion,
};

actions!(k10, [LocalEven, LocalOdd, Global]);
#[global_allocator]
static ALLOCATOR: gpui::CountingAllocator = gpui::CountingAllocator::new(std::alloc::System);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Delivered {
    Local(usize),
    Global,
}

struct Root {
    id: usize,
    focus: FocusHandle,
    log: Rc<RefCell<Vec<Delivered>>>,
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let id = self.id;
        let log = self.log.clone();
        let pane = div().size_full().track_focus(&self.focus);
        if id % 2 == 0 {
            pane.key_context("K10Even")
                .on_action(move |_: &LocalEven, _, _| {
                    log.borrow_mut().push(Delivered::Local(id));
                })
        } else {
            pane.key_context("K10Odd")
                .on_action(move |_: &LocalOdd, _, _| {
                    log.borrow_mut().push(Delivered::Local(id));
                })
        }
    }
}

struct VerifiedBatch {
    actual: Rc<RefCell<Vec<Delivered>>>,
    expected: Rc<Vec<Delivered>>,
}

impl Drop for VerifiedBatch {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert_eq!(*self.actual.borrow(), *self.expected);
        }
    }
}

fn key_events() -> Vec<PlatformInput> {
    let keys = if std::env::var_os("K10_OMIT_LOCAL").is_some() {
        ["ctrl-g", "ctrl-u", "ctrl-u"]
    } else {
        ["ctrl-g", "ctrl-l", "ctrl-u"]
    };
    keys.into_iter()
        .flat_map(|key| {
            let keystroke = Keystroke::parse(key).unwrap();
            [
                PlatformInput::KeyDown(KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held: false,
                    prefer_character_input: false,
                }),
                PlatformInput::KeyUp(KeyUpEvent { keystroke }),
            ]
        })
        .collect()
}

fn run(cx: &mut BenchAppContext, switching: bool, count: usize) {
    const ROUNDS: usize = 16;
    let log = Rc::new(RefCell::new(Vec::with_capacity(2 * ROUNDS)));
    cx.update(|app| {
        app.bind_keys([
            KeyBinding::new("ctrl-l", LocalEven, Some("K10Even")),
            KeyBinding::new("ctrl-l", LocalOdd, Some("K10Odd")),
            KeyBinding::new("ctrl-g", Global, None),
        ]);
        let log = log.clone();
        app.on_action(move |_: &Global, _| log.borrow_mut().push(Delivered::Global));
    });
    let windows = (0..count)
        .map(|id| {
            let mut window = cx.add_empty_window();
            window.update(|window, app| {
                let focus = app.focus_handle();
                window.focus(&focus, app);
                window.replace_root(app, |_, _| Root {
                    id,
                    focus,
                    log: log.clone(),
                });
            });
            window.window_handle()
        })
        .collect::<Vec<AnyWindowHandle>>();
    cx.run_until_idle();
    let first = count - 1;
    let events = Rc::new(key_events());
    let expected = Rc::new(
        (0..ROUNDS)
            .flat_map(|round| {
                let id = if switching {
                    (first + round + 1) % count
                } else {
                    first
                };
                [Delivered::Global, Delivered::Local(id)]
            })
            .collect::<Vec<_>>(),
    );
    cx.bench_batched_task(
        |cx| {
            cx.update(|app| {
                windows[first]
                    .update(app, |_, window, _| window.activate_window())
                    .unwrap()
            });
            cx.run_until_idle();
            log.borrow_mut().clear();
        },
        |_, cx| {
            let events = events.clone();
            let verification = VerifiedBatch {
                actual: log.clone(),
                expected: expected.clone(),
            };
            let handles: [(AnyWindowHandle, usize); ROUNDS] = std::array::from_fn(|round| {
                let id = if switching {
                    (first + round + 1) % count
                } else {
                    first
                };
                (windows[id], id)
            });
            cx.read(|app| {
                app.spawn(async move |app| {
                    for (handle, id) in handles {
                        app.update(|app| {
                            handle
                                .update(app, |_, window, _| window.activate_window())
                                .unwrap();
                        });
                        let events = events.clone();
                        app.spawn(async move |app| {
                            app.update(|app| {
                                let active = app.active_window().expect("active window");
                                assert_eq!(active, handle);
                                assert!(app.is_action_available(&Global));
                                assert_eq!(app.is_action_available(&LocalEven), id % 2 == 0);
                                assert_eq!(app.is_action_available(&LocalOdd), id % 2 == 1);
                                active
                                    .update(app, |_, window, app| {
                                        assert!(window.is_window_active());
                                        for event in events.iter().cloned() {
                                            window.dispatch_event(event, app);
                                        }
                                    })
                                    .unwrap();
                            });
                        })
                        .await;
                    }
                    verification
                })
            })
        },
    );
}

fn benches(criterion: &mut Criterion<BenchMeasurement>) {
    let mut group = criterion.benchmark_group("activate_and_evaluate_shortcuts");
    let mut modes = [("stay", false), ("switch", true)];
    if std::env::var_os("K10_SWITCH_FIRST").is_some() {
        modes.reverse();
    }
    for (name, switching) in modes {
        for count in [2, 8] {
            let id = format!("{name}/{count}");
            group.bench_function(id, |bencher| {
                let report = BenchReport::default();
                let platform = bench_platform(None, Arc::new(NoopTextSystem::new()));
                let mut cx = BenchAppContext::new_with_platform_and_report(
                    platform,
                    None,
                    bencher,
                    report.clone(),
                );
                run(&mut cx, switching, count);
                cx.teardown();
                report.print("16 activations and 96 platform key events");
            });
        }
    }
    group.finish();
}

fn main() {
    let mut criterion = Criterion::default()
        .with_measurement(BenchMeasurement::from_env_or_exit())
        .sample_size(10)
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(2))
        .without_plots()
        .configure_from_args();
    benches(&mut criterion);
    criterion.final_summary();
}
