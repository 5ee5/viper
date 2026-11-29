//! Player input. `keyboard` reads the desktop keys and `touch` turns
//! swipes and taps into gestures; `Controls` merges both into the same
//! answers, so the screens don't care which the player used.

mod keyboard;
mod touch;

use macroquad::input::utils::{register_input_subscriber, repeat_all_miniquad_input};
use macroquad::math::Rect;
use macroquad::miniquad::{EventHandler, TouchPhase};
use macroquad::prelude::{is_key_pressed, screen_height, screen_width, vec2, KeyCode, Vec2};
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

/// Every touch event since the last frame, in order. macroquad's
/// `touches()` keeps only each finger's latest state, so a finger that
/// lands and moves within one frame would be measured from where it had
/// got to, and a quick flick could lose most of its travel.
#[derive(Default)]
struct TouchLog(Vec<(u64, Phase, Vec2)>);

impl EventHandler for TouchLog {
    fn update(&mut self) {}
    fn draw(&mut self) {}

    fn touch_event(&mut self, phase: TouchPhase, id: u64, x: f32, y: f32) {
        let phase = match phase {
            TouchPhase::Started => Phase::Started,
            TouchPhase::Moved => Phase::Moved,
            TouchPhase::Ended => Phase::Ended,
            TouchPhase::Cancelled => Phase::Cancelled,
        };
        self.0.push((id, phase, vec2(x, y)));
    }
}

/// This frame's keys and gestures.
pub struct Controls {
    touch: Touch,
    px_per_dp: f32,
    /// macroquad's id for replaying input events to us, on touch devices
    /// only: events queue for every subscriber until it reads them.
    subscriber: Option<usize>,
    log: TouchLog,
    gestures: Vec<Gesture>,
    /// Where this frame's tap landed, if there was one.
    tap_at: Option<Vec2>,
}

impl Controls {
    pub fn new() -> Self {
        let px_per_dp = platform::touch_px_per_dp();
        Self {
            touch: Touch::new(px_per_dp),
            px_per_dp,
            subscriber: platform::is_touch_device().then(register_input_subscriber),
            log: TouchLog::default(),
            gestures: Vec::new(),
            tap_at: None,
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
        self.tap_at = None;
        let Some(subscriber) = self.subscriber else {
            return;
        };
        repeat_all_miniquad_input(&mut self.log, subscriber);
        for (id, phase, at) in self.log.0.drain(..) {
            if let Some(gesture) = self.touch.feed(id, phase, at, pause_button) {
                if gesture == Gesture::Tap {
                    self.tap_at = Some(at);
                }
                self.gestures.push(gesture);
            }
        }
    }

    fn swiped(&self, dir: Dir) -> bool {
        self.gestures.contains(&Gesture::Swipe(dir))
    }

    /// A tap anywhere but the pause button.
    pub fn tapped(&self) -> bool {
        self.gestures.contains(&Gesture::Tap)
    }

    /// Whether this frame's tap landed in `r`.
    pub fn tapped_in(&self, r: Rect) -> bool {
        self.tap_at.is_some_and(|at| r.contains(at))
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
