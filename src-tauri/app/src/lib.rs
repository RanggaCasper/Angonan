//! Wires modules together and exposes them to the frontend. No business logic.

pub mod plugins;
mod wiring;

pub use wiring::run;
