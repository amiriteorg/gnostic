//! GPU plumbing: device, one full-screen scene, a path tracer, and reading results back. Knows no physics; an
//! experiment hands it a shader and a block of uniforms, or a scene of solids.
mod gpu;
mod outline;
#[cfg(not(target_arch = "wasm32"))]
mod png;
mod scene;
mod tape;
mod target;
mod tracer;
mod tree;
mod viewport;
mod workshop;

pub use gpu::{AdapterReport, Gpu, adapters};
#[cfg(not(target_arch = "wasm32"))]
pub use png::png;
pub use scene::{Entry, Pending, Scene};
/// Until everything submitted is done.
pub fn wait() -> wgpu::PollType {
    wgpu::PollType::wait_indefinitely()
}
pub use tape::Tape;
pub use target::{pixels, texture};
pub use tracer::{Canvas, Seen, Shot, Tracer};
pub use viewport::{Cells, ENOUGH, Frames, Lap, Overlay, PAGE, SETTLED, States, View, Work, levels};
pub use wgpu::TextureFormat;
#[cfg(feature = "slow-start")]
pub use workshop::slow_card;
pub use workshop::{State, Workshop};
