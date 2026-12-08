// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

use std::fmt;

use lemma_window::{AppControl, AppHandler};
pub use lemma_window::{
    FullscreenMode, InputState, KeyCode, LemmaWindow, MouseButton, WindowConfig, WindowError,
};

#[derive(Debug)]
pub enum EngineError {
    Window(WindowError),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::Window(e) => write!(f, "Window error: {e}"),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<WindowError> for EngineError {
    fn from(err: WindowError) -> Self {
        Self::Window(err)
    }
}

/// Конфигурация движка при запуске (сюда позже добавится RenderConfig)
#[derive(Debug, Clone, Default)]
pub struct EngineConfig {
    pub window: WindowConfig,
}

/// Контекст инициализации
pub struct InitContext<'a> {
    pub window: &'a LemmaWindow,
}

/// Покадровый контекст движка
pub struct EngineContext<'a> {
    pub window: &'a LemmaWindow,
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
}

impl<A: LemmaApp> AppHandler for ComposeRunner<A> {
    fn on_init(&mut self, window: &LemmaWindow) {
        let mut ctx = InitContext { window };
        self.app.on_start(&mut ctx);
    }

    fn on_frame(
        &mut self,
        dt: f32,
        window: &LemmaWindow,
        input: &InputState,
        control: &mut AppControl,
    ) {
        let mut ctx = EngineContext {
            window,
            input,
            control,
        };
        self.app.on_update(&mut ctx, dt);
    }

    fn on_resize(&mut self, width: u32, height: u32) {
        self.app.on_resize(width, height);
    }
}

pub struct Engine;

impl Engine {
    pub fn run<A: LemmaApp>(config: EngineConfig, app: A) -> Result<(), EngineError> {
        let runner = ComposeRunner { app };
        lemma_window::run(config.window, runner)?;
        Ok(())
    }
}
