use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui::{
    Animation, AnimationExt, Context, Instant, IntoElement, ParentElement, Render, Styled,
    TestAppContext, Window, canvas, div, fill, px, rgb, size,
};

type Paints = Rc<RefCell<Vec<(Instant, &'static str)>>>;

struct Demo {
    fps: f32,
    sibling: bool,
    paints: Paints,
}

fn animated_bar(id: &'static str, fps: f32, paints: &Paints) -> impl IntoElement {
    let paints = paints.clone();
    div().w_full().h(px(20.0)).with_animation(
        id,
        Animation::new(Duration::from_secs(1))
            .repeat()
            .with_max_fps(fps),
        move |bar, progress| {
            let paints = paints.clone();
            bar.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, cx| {
                        let blue = (progress * 255.0).round() as u32;
                        window.paint_quad(fill(bounds, rgb(0x202000 | blue)));
                        paints
                            .borrow_mut()
                            .push((cx.background_executor().now(), id));
                    },
                )
                .size_full(),
            )
        },
    )
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut content = div().size_full().flex().flex_col().child(animated_bar(
            "primary",
            self.fps,
            &self.paints,
        ));
        if self.sibling {
            content = content.child(animated_bar("sibling", 8.0, &self.paints));
        }
        content
    }
}

fn run(sibling: bool) {
    let mut cx = TestAppContext::single();
    let paints = Paints::default();
    let window = cx.open_window(size(px(100.0), px(100.0)), {
        let paints = paints.clone();
        move |_, _| Demo {
            fps: 10.0,
            sibling,
            paints,
        }
    });
    cx.run_until_parked();

    let executor = cx.executor();
    executor.advance_clock(Duration::from_millis(50));
    window
        .update(&mut cx, |view, _, cx| {
            view.fps = 4.0;
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    executor.advance_clock(Duration::from_millis(275));
    cx.run_until_parked();

    let paints = paints.borrow();
    let start = paints.first().expect("no initial paint").0;
    println!("10 -> 4 FPS at 50 ms; sibling at 8 FPS: {sibling}");
    for &(at, bar) in paints.iter() {
        println!("  {:7.2} ms  {bar}", (at - start).as_secs_f64() * 1_000.0);
    }
}

fn main() {
    run(false);
    run(true);
}
