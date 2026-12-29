//! The island as a library for Android (`android/`). The Java part owns the floating window, the notification and the
//! network, and calls `Core.run` on a thread of its own; `platform/android.rs` is the other end of that.
#![allow(dead_code)] // some parts are only for computers

mod app;
mod behind;
mod core;
mod glass;
#[path = "net_android.rs"]
mod net;
mod paint;
mod platform;
mod scenes;
mod score;
mod settings;
mod view;

slint::include_modules!();
