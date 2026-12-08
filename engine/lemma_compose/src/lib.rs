// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

use std::fmt;

pub use lemma_render::{
    Camera, HardwareProfile, LemmaRenderer, Mat4, MeshData, MeshId, ObjectId, QualityTier, Quat,
    RenderConfig, RenderError, Transform, Vec3, Vertex,
};

use lemma_window::{AppControl, AppHandler};
pub use lemma_window::{
    FullscreenMode, InputState, KeyCode, LemmaWindow, MouseButton, WindowConfig, WindowError,
};

#[derive(Debug)]
pub enum EngineError {
    Window(WindowError),
    Render(RenderError),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::Window(e) => write!(f, "Window error: {e}"),
            EngineError::Render(e) => write!(f, "Render error: {e}"),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<WindowError> for EngineError {
    fn from(err: WindowError) -> Self {
        Self::Window(err)
    }
}

impl From<RenderError> for EngineError {
    fn from(err: RenderError) -> Self {
        Self::Render(err)
    }
}

/// Конфигурация движка при запуске (сюда позже добавится RenderConfig)
#[derive(Debug, Clone, Default)]
pub struct EngineConfig {
    pub window: WindowConfig,
    pub render: RenderConfig,
}

/// Контекст инициализации
pub struct InitContext<'a> {
    pub window: &'a LemmaWindow,
    pub renderer: &'a mut LemmaRenderer,
}

/// Покадровый контекст движка
pub struct EngineContext<'a> {
    pub window: &'a LemmaWindow,
    pub renderer: &'a mut LemmaRenderer,
    pub input: &'a InputState,
    control: &'a mut AppControl,
}

impl<'a> EngineContext<'a> {
    pub fn exit(&mut self) {
        self.control.exit();
    }
}

pub trait LemmaApp {
    fn on_start(&mut self, _ctx: &mut InitContext) {}
    fn on_update(&mut self, _ctx: &mut EngineContext, _dt: f32) {}
    fn on_resize(&mut self, _width: u32, _height: u32) {}
}

struct ComposeRunner<A: LemmaApp> {
    app: A,
    render_config: RenderConfig,
    renderer: Option<LemmaRenderer>,
}

impl<A: LemmaApp> AppHandler for ComposeRunner<A> {
    fn on_init(&mut self, window: &LemmaWindow) {
        let (width, height) = window.physical_size();
        match LemmaRenderer::new_blocking(window.clone(), width, height, self.render_config.clone())
        {
            Ok(mut renderer) => {
                let mut ctx = InitContext {
                    window,
                    renderer: &mut renderer,
                };

                self.app.on_start(&mut ctx);
                self.renderer = Some(renderer);
            }

            Err(err) => {
                eprintln!("Failed to initialize renderer: {err}");
            }
        }
    }

    fn on_frame(
        &mut self,
        dt: f32,
        window: &LemmaWindow,
        input: &InputState,
        control: &mut AppControl,
    ) {
        let Some(ref mut renderer) = self.renderer else {
            control.exit();
            return;
        };

        let mut context = EngineContext {
            window,
            input,
            renderer,
            control,
        };
        self.app.on_update(&mut context, dt);

        if !window.is_minimized() {
            if let Err(err) = renderer.render() {
                eprintln!("Render error: {err}");
            }
        }
    }

    fn on_resize(&mut self, width: u32, height: u32) {
        if let Some(ref mut renderer) = self.renderer {
            renderer.resize(width, height);
        }

        self.app.on_resize(width, height);
    }
}

pub struct Engine;

impl Engine {
    pub fn run<A: LemmaApp>(config: EngineConfig, app: A) -> Result<(), EngineError> {
        let runner = ComposeRunner {
            app,
            render_config: config.render,
            renderer: None,
        };

        lemma_window::run(config.window, runner)?;
        Ok(())
    }
}
