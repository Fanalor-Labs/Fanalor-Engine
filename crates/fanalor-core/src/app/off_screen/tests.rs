//! The system taking the surface away and giving it back, played on a real
//! window: what a phone does, on a desktop that has a screen to try it.

use std::cell::Cell;
use std::rc::Rc;

use fanalor_render::Renderer;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::x11::EventLoopBuilderExtX11;
use winit::window::WindowId;

use super::App;

/// Ticks between one move and the next.
const A_WHILE: u32 = 5;

/// An app whose player looks at another, twice, and comes back.
struct Phone {
    app: App,
    ticks: Rc<Cell<u32>>,
    /// Ticks when it last left or came back.
    since: u32,
    away: u32,
}

impl Phone {
    fn has_surface(&self) -> Option<bool> {
        let renderer = self.app.renderer.as_ref()?;
        Some(renderer.context().has_surface())
    }
}

impl ApplicationHandler for Phone {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.app.new_events(event_loop, cause);
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.app.resumed(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.app.window_event(event_loop, id, event);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.ticks.get() < self.since + A_WHILE {
            return;
        }
        if self.away == 2 {
            // What is left when the new surface would not do.
            self.app
                .renderer
                .as_mut()
                .expect("drawing")
                .release_surface();
            assert!(self.app.plan_recovery(), "a try is due");
            self.since = self.ticks.get();
            self.away += 1;
            return;
        }
        if self.away == 3 {
            assert_eq!(self.has_surface(), Some(true), "on another device");
            event_loop.exit();
            return;
        }
        let device = self.app.renderer.as_ref().map(device_of);
        self.app.suspended(event_loop);
        assert_eq!(self.has_surface(), Some(false), "let go of at once");
        let ticks = self.ticks.get();
        let window = self.app.window.as_ref().expect("a window").id();
        self.app
            .window_event(event_loop, window, WindowEvent::RedrawRequested);
        assert_eq!(self.ticks.get(), ticks, "nothing ticks off the screen");

        self.app.resumed(event_loop);
        assert_eq!(self.has_surface(), Some(true), "made again");
        let now = self.app.renderer.as_ref().map(device_of);
        assert_eq!(now, device, "on the device everything is loaded on");
        self.since = ticks;
        self.away += 1;
    }
}

fn device_of(renderer: &Renderer) -> fanalor_render::wgpu::Device {
    renderer.context().device().clone()
}

/// Needs a display: CI gives it one (`xvfb-run`).
#[test]
#[ignore = "opens a window; run it under X11 or xvfb-run"]
fn an_app_back_on_the_screen_goes_on_drawing_on_the_same_device() {
    let ticks = Rc::new(Cell::new(0));
    let counted = Rc::clone(&ticks);
    let app = App::new(Default::default())
        .with_update(move |_| counted.set(counted.get() + 1))
        .with_simulation();
    let mut phone = Phone {
        app,
        ticks,
        since: 0,
        away: 0,
    };
    let event_loop = EventLoop::builder()
        .with_x11()
        .with_any_thread(true)
        .build()
        .expect("a display");
    event_loop.run_app(&mut phone).expect("ran");
    assert_eq!(phone.away, 3);
    assert!(phone.ticks.get() >= 3 * A_WHILE, "it ticks once it is back");
}
