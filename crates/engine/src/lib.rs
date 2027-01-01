//! One engine for physical things: what they are made of, what happens to them, and instruments that look at them.
pub mod bath;
pub mod blob;
pub mod chime;
pub mod choir;
pub mod desk;
pub mod form;
pub mod gpu;
pub mod heat;
mod hold;
pub mod magnet;
pub mod motion;
pub mod room;
pub mod shape;
pub mod share;
pub mod sound;
pub mod strain;
pub mod thaw;
pub mod vec;
pub mod world;

pub use world::World;

/// Bodies in one world.
pub const MOST: usize = 24;
