//! Viper: a Snake game laid as a Roman floor mosaic.
//!
//! The library holds everything that doesn't need a window, so it can be
//! tested headless. The binary in `main.rs` adds input, drawing and sound.

pub mod core;
pub mod music;
pub mod platform;
pub mod save;
pub mod synth;
