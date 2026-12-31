//! One engine for physical things: what they are made of, what happens to them, and instruments that look at them.
pub mod desk;
pub mod gpu;
pub mod heat;
pub mod room;
pub mod shape;
pub mod vec;
pub mod world;

pub use world::World;

/// Bodies in one world.
pub const MOST: usize = 24;
