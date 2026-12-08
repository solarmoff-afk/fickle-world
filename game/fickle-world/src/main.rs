// Часть проекта Fickle World с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Fickle World

use lemma_compose::{
    Engine, EngineConfig, EngineContext, InitContext, KeyCode, LemmaApp, WindowConfig,
};

struct SandboxGame {
    title_timer: f32,
    frames: u32,
}

impl SandboxGame {
    fn new() -> Self {
        Self {
            title_timer: 0.0,
            frames: 0,
        }
    }
}

impl LemmaApp for SandboxGame {
    fn on_start(&mut self, context: &mut InitContext) {
        let (width, height) = context.window.physical_size();
        println!("Fickle world started! Window size: {width}x{height}");
    }

    fn on_update(&mut self, ctx: &mut EngineContext, dt: f32) {
        self.frames += 1;
        self.title_timer += dt;
        if self.title_timer >= 0.5 {
            let fps = self.frames as f32 / self.title_timer;
            ctx.window
                .set_title(&format!("Fickle world | FPS: {fps:.0}"));
            self.frames = 0;
            self.title_timer = 0.0;
        }

        if ctx.input.is_key_just_pressed(KeyCode::Tab) {
            let locked = ctx.window.is_cursor_locked();
            ctx.window.set_cursor_locked(!locked);
        }

        if ctx.input.is_key_just_pressed(KeyCode::Escape) {
            ctx.exit();
        }
    }

    fn on_resize(&mut self, width: u32, height: u32) {
        println!("Resized: {width}x{height}");
    }
}

fn main() {
    let config = EngineConfig {
        window: WindowConfig {
            title: "Fickle world".to_string(),
            width: 1280,
            height: 720,
            ..Default::default()
        },
    };

    if let Err(err) = Engine::run(config, SandboxGame::new()) {
        eprintln!("Fatal engine error: {err}");
    }
}
