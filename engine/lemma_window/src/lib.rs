pub mod config;
pub mod input;
pub mod window;

use std::fmt;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::error::{EventLoopError, OsError};
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, DeviceEvents, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{Fullscreen, Window, WindowId};

pub use config::{FullscreenMode, WindowConfig};
pub use input::{InputState, KeyCode, MouseButton};
pub use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
pub use window::LemmaWindow;

#[derive(Debug)]
pub enum WindowError {
    EventLoop(EventLoopError),
    WindowCreation(OsError),
}

impl fmt::Display for WindowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WindowError::EventLoop(e) => write!(f, "Event loop error: {e}"),
            WindowError::WindowCreation(e) => write!(f, "Window creation error: {e}"),
        }
    }
}

impl std::error::Error for WindowError {}

impl From<EventLoopError> for WindowError {
    fn from(err: EventLoopError) -> Self {
        Self::EventLoop(err)
    }
}

impl From<OsError> for WindowError {
    fn from(err: OsError) -> Self {
        Self::WindowCreation(err)
    }
}

/// Управление циклом окна изнутри движка
pub struct AppControl {
    should_exit: bool,
}

impl AppControl {
    pub fn exit(&mut self) {
        self.should_exit = true;
    }
}

/// Главный трейт приложения который реализует движок
pub trait AppHandler {
    /// Вызывается один раз после создания окна (время инициализировать lemma_render)
    fn on_init(&mut self, window: &LemmaWindow);

    /// Метод вызывается каждый кадр, поле dt (дельта тайм) пердаётся в секундах
    fn on_frame(
        &mut self,
        dt: f32,
        window: &LemmaWindow,
        input: &InputState,
        control: &mut AppControl,
    );

    /// Изменение физического размера окна (обновление surface/камеры)
    fn on_resize(&mut self, _width: u32, _height: u32) {}

    /// Актуально для мобильных платформ (потеря и возврат графического контекста)
    fn on_suspend(&mut self) {}
    fn on_resume(&mut self, _window: &LemmaWindow) {}
}

struct AppRunner<H: AppHandler> {
    config: WindowConfig,
    handler: H,
    window: Option<LemmaWindow>,
    input: InputState,
    last_frame: Instant,
    initialized: bool,
}

impl<H: AppHandler> ApplicationHandler for AppRunner<H> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(ref win) = self.window {
            self.handler.on_resume(win);
            return;
        }

        event_loop.listen_device_events(DeviceEvents::Always);

        let mut attrs = Window::default_attributes()
            .with_title(&self.config.title)
            .with_inner_size(LogicalSize::new(self.config.width, self.config.height))
            .with_resizable(self.config.resizable);

        if self.config.fullscreen == FullscreenMode::Borderless {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }

        match event_loop.create_window(attrs) {
            Ok(raw_win) => {
                let lemma_win = LemmaWindow::new(raw_win);
                if self.config.lock_cursor_on_start {
                    lemma_win.set_cursor_locked(true);
                }

                if !self.initialized {
                    self.handler.on_init(&lemma_win);
                    self.initialized = true;
                }

                self.last_frame = Instant::now();
                lemma_win.request_redraw();
                self.window = Some(lemma_win);
            }
            Err(e) => {
                eprintln!("Failed to create window: {e}");
                event_loop.exit();
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.input.clear_all();
        self.handler.on_suspend();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Focused(false) => {
                self.input.clear_all();
            }
            WindowEvent::Resized(size) => {
                self.handler.on_resize(size.width, size.height);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    self.input.handle_key(code, pressed, event.repeat);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                self.input.handle_mouse_button(button, pressed);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.input
                    .set_cursor_position(position.x as f32, position.y as f32);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x, y),
                    MouseScrollDelta::PixelDelta(pos) => (pos.x as f32, pos.y as f32),
                };
                self.input.add_scroll_delta(dx, dy);
            }
            WindowEvent::RedrawRequested => {
                let Some(ref window) = self.window else {
                    return;
                };

                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f32().min(0.25);
                self.last_frame = now;

                let mut control = AppControl { should_exit: false };
                self.handler.on_frame(dt, window, &self.input, &mut control);
                self.input.end_frame();

                if control.should_exit {
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            self.input.add_mouse_delta(dx as f32, dy as f32);
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(ref window) = self.window {
            window.request_redraw();
        }
    }
}

/// Эта функция запускает цикл окна, в котором и происходит рендер. Она блокирует текущий
/// поток и разблокирует только при закрытии окна
pub fn run<H: AppHandler>(config: WindowConfig, handler: H) -> Result<(), WindowError> {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut runner = AppRunner {
        config,
        handler,
        window: None,
        input: InputState::new(),
        last_frame: Instant::now(),
        initialized: false,
    };

    event_loop.run_app(&mut runner)?;
    Ok(())
}
