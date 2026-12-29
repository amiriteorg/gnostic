//! The platform: files, messages and preferences.
#[cfg(target_arch = "wasm32")]
mod imp {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(module = "/web/host.js")]
    extern "C" {
        pub fn save(name: &str, text: &str);
        #[wasm_bindgen(js_name = open)]
        fn open_file(done: &Closure<dyn FnMut(String)>);
        #[wasm_bindgen(js_name = onDrop)]
        fn on_drop(done: &Closure<dyn FnMut(String)>);
        pub fn announce(text: &str);
        pub fn ready();
        pub fn fail(text: &str);
        #[wasm_bindgen(js_name = prefersStill)]
        pub fn prefers_still() -> bool;
        #[wasm_bindgen(js_name = forcesWebgl)]
        pub fn forces_webgl() -> bool;
    }

    /// The callback lives as long as the page, because a file may arrive at any time.
    fn keep(done: impl FnMut(String) + 'static) -> Closure<dyn FnMut(String)> {
        Closure::new(done)
    }
    pub fn open(done: impl FnMut(String) + 'static) {
        let c = keep(done);
        open_file(&c);
        c.forget();
    }
    pub fn listen_for_drops(done: impl FnMut(String) + 'static) {
        let c = keep(done);
        on_drop(&c);
        c.forget();
    }
    pub const SAVED_TO: &str = "your downloads";
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::{fs, path::Path};

    pub fn save(name: &str, text: &str) {
        let written = fs::create_dir_all("out").and_then(|()| fs::write(Path::new("out").join(name), text));
        if let Err(e) = written {
            log::error!("could not write out/{name}: {e}");
        }
    }
    pub fn announce(_: &str) {}
    pub fn ready() {}
    pub fn fail(text: &str) {
        eprintln!("{text}");
    }
    pub fn prefers_still() -> bool {
        false
    }
    pub fn forces_webgl() -> bool {
        false
    }
    pub const SAVED_TO: &str = "the out folder";
}
pub use imp::*;
