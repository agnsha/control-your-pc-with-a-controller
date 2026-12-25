//! How long the busiest page takes to draw at common window sizes.

use brain::{Method, Typist};
use model::PadFamily;
use screen::{ButtonNames, Floating, Painter, Scene, TypingPage};

fn main() -> Result<(), &'static str> {
    let mut painter = Painter::new()?;
    let page = Scene::Typing(Box::new(TypingPage {
        way: "Tilt and swipe".into(),
        stage: "Phrase 3".into(),
        progress: 0.4,
        wanted: "the pool opens again in may".into(),
        typed: "the pool opens".into(),
        view: Typist::new(Method::GyroSwipe, 2).view(),
        names: ButtonNames(PadFamily::DualShock4),
        picks: true,
    }));
    for (width, height) in [(1200, 760), (1920, 1080), (2560, 1440), (3840, 2160)] {
        painter.draw(&page, width, height);
        let started = std::time::Instant::now();
        (0..50).for_each(|_| painter.draw(&page, width, height));
        println!("{width} x {height}: {:.1?} a picture", started.elapsed() / 50);
    }

    // The floating keyboard on a usual, a large and a very large screen.
    let view = Typist::new(Method::GyroSwipe, 2).view();
    let mut floating = Floating::new()?;
    for width in [845.0_f32, 1126.0, 1690.0] {
        let mut copy = Vec::new();
        let started = std::time::Instant::now();
        for _ in 0..50 {
            floating.keyboard(&view, ButtonNames(PadFamily::DualShock4), width);
            let (w, h) = floating.canvas().size();
            copy.resize((w * h) as usize, 0);
            floating.canvas().copy_see_through(&mut copy);
        }
        println!("keyboard {width} wide: {:.1?} a picture", started.elapsed() / 50);
    }
    Ok(())
}
