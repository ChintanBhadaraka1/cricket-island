//! macOS: Slint's winit backend.

use super::Stage;
use slint::PlatformError;

#[derive(Clone)]
pub struct Desktop;

impl Desktop {
    pub fn install() -> Result<Self, PlatformError> {
        Ok(Self)
    }
    pub fn set_stage(&self, _: Stage) {}
    pub fn set_visible(&self, _: bool) {}
}
