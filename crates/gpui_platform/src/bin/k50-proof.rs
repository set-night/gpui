use gpui::{
    App, AppContext, Bounds, Context, ImageFrame, ImageSource, RenderImage, Window, WindowBounds,
    WindowDecorations, WindowOptions, div, img, point, prelude::*, px, rgb, size,
};
use std::{path::PathBuf, sync::Arc, time::Duration};

struct Gallery {
    width: u32,
    height: u32,
    images: Vec<Arc<RenderImage>>,
    marker: u32,
    pulse: u32,
}

impl Gallery {
    fn load(&mut self, generation: u8) {
        let count = 262_144 / (self.width * self.height * 4);
        self.images = (0..count)
            .map(|index| {
                let mut bytes = Vec::with_capacity((self.width * self.height * 4) as usize);
                for y in 0..self.height {
                    for x in 0..self.width {
                        let blue = 31 + 19 * generation + if x >= self.width / 2 { 41 } else { 0 };
                        let green = 67 + if y >= self.height / 2 { 43 } else { 0 };
                        let red = 108 + index as u8 * 3;
                        bytes.extend_from_slice(&[blue, green, red, 255]);
                    }
                }
                let frame =
                    ImageFrame::from_bgra(self.width, self.height, bytes, Duration::ZERO).unwrap();
                Arc::new(RenderImage::from_frames([frame]))
            })
            .collect();
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let marker = if self.pulse > 0 {
            self.pulse -= 1;
            window.request_animation_frame();
            0x346000 + self.pulse
        } else {
            self.marker
        };
        div()
            .relative()
            .size_full()
            .bg(rgb(0x16283a))
            .child(
                div()
                    .absolute()
                    .left(px(8.))
                    .top(px(8.))
                    .size(px(8.))
                    .bg(rgb(marker)),
            )
            .children(self.images.iter().enumerate().map(|(index, image)| {
                let x = 24 + index as u32 % 4 * (self.width + 8);
                let y = 32 + index as u32 / 4 * (self.height + 8);
                img(ImageSource::Render(image.clone()))
                    .absolute()
                    .left(px(x as f32))
                    .top(px(y as f32))
                    .w(px(self.width as f32))
                    .h(px(self.height as f32))
            }))
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let control = PathBuf::from(args.next().unwrap());
    let width = args.next().unwrap().parse().unwrap();
    let height = args.next().unwrap().parse().unwrap();
    gpui_platform::application().run(move |cx: &mut App| {
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(20.), px(20.)),
                    size(px(600.), px(420.)),
                ))),
                titlebar: None,
                window_decorations: Some(WindowDecorations::Server),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("K50 GPUI");
                cx.new(|_| Gallery {
                    width,
                    height,
                    images: Vec::new(),
                    marker: 0x384950,
                    pulse: 0,
                })
            },
        );
        cx.spawn(async move |cx| {
            let handle = opening.await.expect("X11 window");
            let mut previous = 0;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let Ok(command) = std::fs::read_to_string(&control) else {
                    continue;
                };
                let command: u32 = command.trim().parse().unwrap();
                if command == previous {
                    continue;
                }
                previous = command;
                eprintln!("K50 phase={command}");
                if command == 8 {
                    cx.update(|cx| cx.quit());
                    break;
                }
                handle
                    .update(cx, |gallery, window, cx| {
                        gallery.marker = 0x384950 + 8 * command;
                        match command {
                            1 | 4 | 7 => gallery.load(match command {
                                1 => 1,
                                4 => 2,
                                _ => 3,
                            }),
                            2 | 5 => {
                                for image in std::mem::take(&mut gallery.images) {
                                    window.drop_image(image).unwrap();
                                }
                            }
                            3 => return,
                            6 => gallery.pulse = 68,
                            _ => unreachable!(),
                        }
                        cx.notify();
                    })
                    .unwrap();
            }
        })
        .detach();
    });
}
