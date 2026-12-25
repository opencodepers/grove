//! A clock that works on the desktop and in the browser.
//!
//! The desktop uses the system monotonic clock. The browser uses the page
//! clock (`Date.now`), so timing never asks for a thread the wasm runtime does
//! not have.

#[cfg(not(target_arch = "wasm32"))]
pub use std::time::Instant;

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug)]
pub struct Instant(f64);

#[cfg(target_arch = "wasm32")]
impl Instant {
    pub fn now() -> Self {
        Self(js_sys::Date::now())
    }

    pub fn elapsed(&self) -> std::time::Duration {
        let millis = (js_sys::Date::now() - self.0).max(0.0);
        std::time::Duration::from_secs_f64(millis / 1000.0)
    }
}
