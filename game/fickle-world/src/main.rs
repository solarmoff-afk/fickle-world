// Часть проекта Fickle World с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Fickle World

use lemma_compose::{
    Engine, EngineConfig, EngineContext, InitContext, KeyCode, LemmaApp, MeshData, ObjectId, Quat,
    RenderConfig, Transform, Vec3, WindowConfig,
};

struct SandboxGame {
    title_timer: f32,
    frames: u32,
    cube_id: Option<ObjectId>,
}

impl SandboxGame {
    fn new() -> Self {
        Self {
            title_timer: 0.0,
            frames: 0,
            cube_id: None,
        }
    }
}

impl LemmaApp for SandboxGame {
    fn on_start(&mut self, context: &mut InitContext) {
        let (width, height) = context.window.physical_size();
        println!("Fickle world started! Window size: {width}x{height}");
        println!(
            "GPU: {} ({:?}, Tier: {:?})",
            context.renderer.profile.adapter_name,
            context.renderer.profile.backend,
            context.renderer.profile.active_tier
        );

        let cube_mesh = context.renderer.create_mesh(&MeshData::cube(1.5));
        let cube = context
            .renderer
            .spawn_object(Some(cube_mesh), Transform::from_position(Vec3::ZERO));
        self.cube_id = Some(cube);

        context.renderer.camera.position = Vec3::new(0.0, 1.5, 4.5);
        context.renderer.camera.look_at(Vec3::ZERO);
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

        if let Some(cube_id) = self.cube_id
            && let Some(transform) = ctx.renderer.scene.transform_mut(cube_id)
        {
            transform.rotation *= Quat::from_rotation_y(0.8 * dt);
        }

        if ctx.input.is_key_just_pressed(KeyCode::Tab) {
            let locked = ctx.window.is_cursor_locked();
            ctx.window.set_cursor_locked(!locked);
        }

        if ctx.input.is_key_just_pressed(KeyCode::KeyL) {
            let cam_locked = ctx.renderer.camera.is_locked();
            ctx.renderer.camera.set_locked(!cam_locked);
        }

        if ctx.window.is_cursor_locked() {
            let sensitivity = 0.0025;
            let (dx, dy) = ctx.input.mouse_delta();
            ctx.renderer
                .camera
                .rotate_fps(dx * sensitivity, -dy * sensitivity);
        }

        let speed = if ctx.input.is_key_down(KeyCode::ControlLeft) {
            10.0
        } else {
            4.5
        };

        let mut forward = 0.0;
        let mut right = 0.0;
        let mut up = 0.0;

        if ctx.input.is_key_down(KeyCode::KeyW) {
            forward += 1.0;
        }
        if ctx.input.is_key_down(KeyCode::KeyS) {
            forward -= 1.0;
        }
        if ctx.input.is_key_down(KeyCode::KeyD) {
            right += 1.0;
        }
        if ctx.input.is_key_down(KeyCode::KeyA) {
            right -= 1.0;
        }
        if ctx.input.is_key_down(KeyCode::Space) {
            up += 1.0;
        }
        if ctx.input.is_key_down(KeyCode::ShiftLeft) {
            up -= 1.0;
        }

        let cam = &mut ctx.renderer.camera;
        if !cam.is_locked() {
            let move_dir = cam.forward() * forward + cam.right() * right + Vec3::Y * up;
            cam.position += move_dir * speed * dt;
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
        render: RenderConfig::default(),
    };

    if let Err(err) = Engine::run(config, SandboxGame::new()) {
        eprintln!("Fatal engine error: {err}");
    }
}
