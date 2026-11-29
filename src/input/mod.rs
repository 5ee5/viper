//! Player input. `keyboard` reads the desktop keys and `touch` turns
//! swipes and taps into gestures; `Controls` merges both into the same
//! answers, so the screens don't care which the player used.

mod keyboard;
mod touch;

use macroquad::input::TouchPhase;
use macroquad::math::Rect;
use macroquad::prelude::{is_key_pressed, screen_height, screen_width, touches, vec2, KeyCode};
use viper::core::game::Input;
use viper::core::grid::Dir;
use viper::platform;

use crate::render;

pub use keyboard::pressed;
use touch::{Gesture, Phase, Touch};

/// The height kept clear at the top of a portrait screen for the pause
/// button, in pixels.
pub fn pause_band() -> f32 {
    touch::pause_band(platform::touch_px_per_dp())
}

/// This frame's keys and gestures.
pub struct Controls {
    touch: Touch,
    px_per_dp: f32,
    gestures: Vec<Gesture>,
}

impl Controls {
    pub fn new() -> Self {
        let px_per_dp = platform::touch_px_per_dp();
        Self {
            touch: Touch::new(px_per_dp),
            px_per_dp,
            gestures: Vec::new(),
        }
    }

    /// Where the pause button is drawn, on touch devices only.
    pub fn pause_button(&self) -> Option<Rect> {
        platform::is_touch_device()
            .then(|| touch::pause_button(vec2(screen_width(), screen_height()), self.px_per_dp))
    }

    /// Read this frame's touches. `pause_button` is the button's rect
    /// while the game shows it.
    pub fn poll(&mut self, pause_button: Option<Rect>) {
        self.gestures.clear();
        if !platform::is_touch_device() {
            return;
        }
        let mut current = touches();
        current.sort_by_key(|t| t.id);
        for t in current {
            let phase = match t.phase {
                TouchPhase::Started => Phase::Started,
                TouchPhase::Moved => Phase::Moved,
                TouchPhase::Ended => Phase::Ended,
                TouchPhase::Cancelled => Phase::Cancelled,
                TouchPhase::Stationary => continue,
            };
            self.gestures
                .extend(self.touch.feed(t.id, phase, t.position, pause_button));
        }
    }

    fn swiped(&self, dir: Dir) -> bool {
        self.gestures.contains(&Gesture::Swipe(dir))
    }

    /// A tap anywhere but the pause button.
    pub fn tapped(&self) -> bool {
        self.gestures.contains(&Gesture::Tap)
    }

    /// Android's back button. It does what Esc does.
    pub fn back(&self) -> bool {
        is_key_pressed(KeyCode::Back)
    }

    /// This frame's game input: keys first, then swipes in the order made.
    /// Turns are what the player sees, so on a turned board they are
    /// turned back to the game's directions.
    pub fn game_input(&self) -> Input {
        let mut input = keyboard::game_input();
        input
            .turns
            .extend(self.gestures.iter().filter_map(|g| match g {
                Gesture::Swipe(dir) => Some(*dir),
                _ => None,
            }));
        if render::board_turned() {
            for turn in &mut input.turns {
                *turn = render::unturn_dir(*turn);
            }
        }
        input.toggle_pause |= self.back() || self.gestures.contains(&Gesture::Pause);
        input
    }

    pub fn menu_up(&self) -> bool {
        keyboard::menu_up() || self.swiped(Dir::Up)
    }

    pub fn menu_down(&self) -> bool {
        keyboard::menu_down() || self.swiped(Dir::Down)
    }

    pub fn confirm(&self) -> bool {
        keyboard::confirm() || self.tapped()
    }
}
