//! The gnostic shell. The same code draws in a browser and in a desktop window.
pub mod app;
#[cfg(not(target_arch = "wasm32"))]
pub mod desk;
pub mod gpu_check;
mod host;
mod mark;
mod overlay;
pub mod session;
mod style;
mod ui;

#[cfg(target_arch = "wasm32")]
mod web {
    use wasm_bindgen::prelude::*;
    use winit::platform::web::EventLoopExtWebSys;

    #[wasm_bindgen(start)]
    fn start() {
        console_error_panic_hook::set_once();
        _ = console_log::init_with_level(log::Level::Warn);
        match winit::event_loop::EventLoop::with_user_event().build() {
            Ok(event_loop) => {
                let app = crate::app::App::new(&event_loop, None);
                event_loop.spawn_app(app);
            }
            Err(e) => crate::host::fail(&format!("This could not start: {e}")),
        }
    }

    /// The current state as JSON, for automated tests.
    #[wasm_bindgen]
    pub fn state() -> String {
        crate::app::STATE.with_borrow(Clone::clone)
    }
}
