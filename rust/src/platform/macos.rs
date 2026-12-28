//! macOS: Slint's winit backend.

use super::{Item, Signal, Stage};
use slint::PlatformError;

#[derive(Clone)]
pub struct Desktop;

impl Desktop {
    pub fn install() -> Result<Self, PlatformError> {
        Ok(Self)
    }
    pub fn set_stage(&self, _: Stage) {}
    pub fn set_visible(&self, _: bool) {}
    pub fn listen(&self, _: impl Fn(Signal) + 'static) {}
    pub fn set_tray(&self) {}
    pub fn set_menu(&self, _: Vec<Item>) {}
    pub fn set_tip(&self, _: &str) {}
    pub fn raise(&self) {}
}

pub fn dark() -> bool {
    true
}
pub fn accent() -> Option<(u8, u8, u8)> {
    None
}
pub fn reduced_motion() -> bool {
    false
}
pub fn config_folder() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .map_or_else(std::env::temp_dir, |h| std::path::PathBuf::from(h).join("Library/Application Support"))
}
pub fn open_page(url: &str) {
    if url.starts_with("https://") {
        let _ = std::process::Command::new("open").arg(url).status();
    }
}
pub fn starts_at_login() -> bool {
    false
}
pub fn set_starts_at_login(_: bool) {}
