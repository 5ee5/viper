//! Keyboard to `core::Input`. Presses are latched once per frame; the core
//! queues the turns, so nothing here depends on how many steps a frame runs.

use macroquad::prelude::{is_key_pressed, KeyCode};
use viper::core::game::Input;
use viper::core::grid::Dir;

const TURN_KEYS: [(Dir, [KeyCode; 2]); 4] = [
    (Dir::Up, [KeyCode::Up, KeyCode::W]),
    (Dir::Down, [KeyCode::Down, KeyCode::S]),
    (Dir::Left, [KeyCode::Left, KeyCode::A]),
    (Dir::Right, [KeyCode::Right, KeyCode::D]),
];

pub fn pressed(keys: &[KeyCode]) -> bool {
    keys.iter().any(|&k| is_key_pressed(k))
}

/// This frame's game input. Key repeat doesn't count as a press, so holding
/// a key does nothing extra.
pub fn game_input() -> Input {
    let turns = TURN_KEYS
        .iter()
        .filter(|(_, keys)| pressed(keys))
        .map(|&(dir, _)| dir)
        .collect();
    Input {
        turns,
        toggle_pause: pressed(&[KeyCode::P, KeyCode::Escape]),
    }
}

pub fn menu_up() -> bool {
    pressed(&[KeyCode::Up, KeyCode::W])
}

pub fn menu_down() -> bool {
    pressed(&[KeyCode::Down, KeyCode::S])
}

pub fn confirm() -> bool {
    pressed(&[KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space])
}
