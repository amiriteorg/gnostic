//! Joins solvers that each own part of one experiment. A window of time is accepted by all of them or by none.
pub mod contract;
pub mod recording;
pub mod runner;
pub mod signal;

pub use contract::*;
pub use recording::Recording;
pub use runner::{Failure, Generation, Link, Relaxation, Runner, Settings, Stop};
pub use signal::Signal;

#[cfg(test)]
mod tests;
