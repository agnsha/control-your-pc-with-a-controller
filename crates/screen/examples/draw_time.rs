//! How long the busiest page takes to draw at common window sizes.

use brain::{Method, Typist};
use model::PadFamily;
use screen::{ButtonNames, Painter, Scene, TypingPage};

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
    Ok(())
}
