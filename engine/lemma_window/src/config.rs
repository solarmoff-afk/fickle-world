// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullscreenMode {
    Windowed,
    Borderless,
}

#[derive(Debug, Clone)]
pub struct WindowConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub resizable: bool,
    pub fullscreen: FullscreenMode,
    pub lock_cursor_on_start: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "Lemma game".to_string(),
            width: 1280,
            height: 720,
            resizable: true,
            fullscreen: FullscreenMode::Windowed,
            lock_cursor_on_start: false,
        }
    }
}
