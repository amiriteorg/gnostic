//! Lumped circuits with ideal delay lines, stepped by the implicit midpoint rule.
//!
//! The rule solves for averages over each step. Charge is conserved to rounding, and the energy of every element
//! adds up to rounding too, so what the ledger shows is a real error and not an artefact of the integrator.
mod block;
mod net;

pub use block::{Block, Port, Sense, Trace};
pub use net::{
    Action, Drive, Mos, Netlist, Node, Program, Segment, State, Step, Trigger, When, channel_current,
    eliminate,
};

#[cfg(test)]
mod tests;
