//! The window: shows pictures and passes on keys and clicks.

use crate::engine::Engine;
use crate::files::{self, Files};
use crate::flow::{Flow, Go, Input};
use recorder::Entry;
use screen::{Message, PAGE, Painter, Scene};
use std::error::Error;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const TITLE: &str = "Controller typing test";

/// Opens the window and runs until it is closed.
///
/// # Errors
/// If the window or the test can't start.
pub fn run(files: Files, replay: Option<Vec<Entry>>) -> Result<(), Box<dyn Error>> {
    let found = files.load();
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |t| t.as_secs());
    let mut flow = Flow::new(found.settings, found.rows, files::today(), files.place(), seed);
    if let Some(notice) = found.notice {
        flow.notify(notice);
    }
    let events = EventLoop::<()>::with_user_event().build()?;
    let proxy = events.create_proxy();
    let engine = Engine::start(flow, files, replay, move || {
        if proxy.send_event(()).is_err() {
            // The window is closing, so nobody needs the picture.
        }
    })?;
    show(events, Some(engine), Scene::Message(Message::default()))
}

/// Shows one sentence in a window, for problems at the start.
pub fn show_problem(problem: &str) {
    let page = Scene::Message(Message {
        title: "The typing test can't start".into(),
        lines: vec![problem.to_owned()],
        ..Message::default()
    });
    let shown = EventLoop::<()>::with_user_event()
        .build()
        .map_err(Into::into)
        .and_then(|events| show(events, None, page));
    if let Err(e) = shown {
        // No window at all: the console is the last place left to say it.
        eprintln!("{problem}\n{e}");
    }
}

fn show(events: EventLoop<()>, engine: Option<Engine>, first: Scene) -> Result<(), Box<dyn Error>> {
    events.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        painter: Painter::new()?,
        context: softbuffer::Context::new(events.owned_display_handle())?,
        engine,
        scene: first,
        open: None,
        mouse: PhysicalPosition::new(-1.0, -1.0),
        problem: None,
    };
    events.run_app(&mut app)?;
    app.problem.map_or(Ok(()), Err)
}

struct Open {
    window: Rc<Window>,
    surface: softbuffer::Surface<OwnedDisplayHandle, Rc<Window>>,
}

struct App {
    painter: Painter,
    context: softbuffer::Context<OwnedDisplayHandle>,
    engine: Option<Engine>,
    scene: Scene,
    open: Option<Open>,
    mouse: PhysicalPosition<f64>,
    problem: Option<Box<dyn Error>>,
}

impl App {
    fn open_window(&mut self, events: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let (width, height) = PAGE;
        let look = Window::default_attributes()
            .with_title(TITLE)
            .with_inner_size(LogicalSize::new(width, height))
            .with_min_inner_size(LogicalSize::new(width / 2.0, height / 2.0));
        let window = Rc::new(events.create_window(look)?);
        let surface = softbuffer::Surface::new(&self.context, Rc::clone(&window))?;
        window.request_redraw();
        self.open = Some(Open { window, surface });
        Ok(())
    }

    fn draw(&mut self) -> Result<(), softbuffer::SoftBufferError> {
        let Some(open) = &mut self.open else { return Ok(()) };
        let size = open.window.inner_size();
        // A minimised window has no size and needs no picture.
        let (Some(width), Some(height)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(());
        };
        open.surface.resize(width, height)?;
        self.painter.draw(&self.scene, size.width, size.height);
        let mut buffer = open.surface.buffer_mut()?;
        self.painter.canvas().copy_to(&mut buffer);
        open.window.pre_present_notify();
        buffer.present()
    }

    fn redraw(&self) {
        if let Some(open) = &self.open {
            open.window.request_redraw();
        }
    }

    fn send(&self, input: Input) {
        if let Some(engine) = &self.engine {
            engine.send(input);
        }
    }

    fn stop(&mut self, events: &ActiveEventLoop, problem: Box<dyn Error>) {
        self.problem = Some(problem);
        events.exit();
    }
}

// The window library has dozens of events and keys; the rest are not ours.
#[allow(clippy::wildcard_enum_match_arm)]
impl ApplicationHandler<()> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_none()
            && let Err(e) = self.open_window(events)
        {
            self.stop(events, e);
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, (): ()) {
        // The picture is taken when the screen is ready for it, so a slow
        // screen skips pictures instead of falling behind.
        self.redraw();
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.engine = None;
                events.exit();
            }
            WindowEvent::RedrawRequested => {
                if let Some(scene) = self.engine.as_ref().and_then(Engine::picture) {
                    self.scene = scene;
                }
                if let Err(e) = self.draw() {
                    self.stop(events, e.into());
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.redraw(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let go = match event.logical_key {
                    Key::Named(NamedKey::ArrowUp) => Go::Up,
                    Key::Named(NamedKey::ArrowDown) => Go::Down,
                    Key::Named(NamedKey::ArrowLeft) => Go::Left,
                    Key::Named(NamedKey::ArrowRight) => Go::Right,
                    Key::Named(NamedKey::Enter) if !event.repeat => Go::Ok,
                    Key::Named(NamedKey::Escape) if !event.repeat => Go::Back,
                    _ => return,
                };
                self.send(Input::Go(go));
            }
            WindowEvent::CursorMoved { position, .. } => self.mouse = position,
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                if let Some(row) = self.painter.row_at(self.mouse.x as f32, self.mouse.y as f32) {
                    self.send(Input::Click(row));
                }
            }
            _ => {}
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // Stops the threads and closes the recording before the app ends.
        self.engine = None;
    }
}
