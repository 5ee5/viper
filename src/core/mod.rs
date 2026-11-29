//! Platform-independent game logic. Nothing in here touches macroquad, so it
//! is unit-testable headless.
//!
//! This is a port of the C++ Viper (`~/code/Viper`): board size, wrapping,
//! food weights, scoring, the speed curve and the collision rule all match it.

pub mod food;
pub mod game;
pub mod grid;
pub mod rng;
