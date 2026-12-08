// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use winit::window::{CursorGrabMode, Fullscreen, Window};

use crate::config::FullscreenMode;

#[derive(Clone, Debug)]
pub struct LemmaWindow {
    inner: Arc<Window>,
    cursor_locked: Arc<AtomicBool>,
}

impl LemmaWindow {
    pub(crate) fn new(window: Window) -> Self {
        Self {
            inner: Arc::new(window),
            cursor_locked: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Физический размер окна в пикселях, так как именно в таком формате его принимает wgpu
    pub fn physical_size(&self) -> (u32, u32) {
        let size = self.inner.inner_size();
        (size.width, size.height)
    }

    pub fn scale_factor(&self) -> f64 {
        self.inner.scale_factor()
    }

    pub fn aspect_ratio(&self) -> f32 {
        let (w, h) = self.physical_size();
        if h == 0 {
            1.0
        } else {
            w as f32 / h as f32
        }
    }

    pub fn is_minimized(&self) -> bool {
        let (w, h) = self.physical_size();
        w == 0 || h == 0
    }

    pub fn set_title(&self, title: &str) {
        self.inner.set_title(title);
    }

    pub fn is_cursor_locked(&self) -> bool {
        self.cursor_locked.load(Ordering::Relaxed)
    }

    /// Захват и скрытие курсора (для FPS-камеры)
    pub fn set_cursor_locked(&self, locked: bool) {
        if locked {
            let res = self
                .inner
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.inner.set_cursor_grab(CursorGrabMode::Confined));

            if res.is_ok() {
                self.inner.set_cursor_visible(false);
                self.cursor_locked.store(true, Ordering::Relaxed);
            }
        } else {
            let _ = self.inner.set_cursor_grab(CursorGrabMode::None);
            self.inner.set_cursor_visible(true);
            self.cursor_locked.store(false, Ordering::Relaxed);
        }
    }

    pub fn set_fullscreen(&self, mode: FullscreenMode) {
        match mode {
            FullscreenMode::Windowed => self.inner.set_fullscreen(None),
            FullscreenMode::Borderless => {
                self.inner
                    .set_fullscreen(Some(Fullscreen::Borderless(None)));
            }
        }
    }

    pub fn request_redraw(&self) {
        self.inner.request_redraw();
    }

    pub fn raw_arc(&self) -> Arc<Window> {
        Arc::clone(&self.inner)
    }
}

impl HasWindowHandle for LemmaWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.inner.window_handle()
    }
}

impl HasDisplayHandle for LemmaWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.inner.display_handle()
    }
}
