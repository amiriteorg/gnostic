//! Work done beside the interface: threads with a short queue, bricks made on demand, and solvers in processes of
//! their own.
mod bricks;
mod pool;
mod remote;

pub use bricks::{Bricks, Counts, Key, Make, Slots, Stop};
pub use pool::{Cancel, Outcome, Pool, Refused};
pub use remote::{Remote, serve};
