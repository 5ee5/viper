//! Swipes and taps to gestures. This is pure: touch positions go in and
//! gestures come out, so it is tested without a window. `mod.rs` feeds it
//! macroquad's touches once a frame.
//!
//! A swipe fires as soon as the finger has travelled far enough, then
//! measures again from where it fired, so one drag can chain several
//! turns. Distances are in dp and converted with the screen's density.

use macroquad::math::{Rect, Vec2};
use viper::core::grid::Dir;

/// How far a finger travels, in dp, before it is a swipe. About 1/11 inch
/// (2 mm): a flick turns at once and turns chain quickly in one drag, yet
/// a thumb resting on the glass doesn't turn. 24 dp felt sluggish on a
/// Galaxy A54.
pub const SWIPE_DP: f32 = 14.0;
/// A touch that never swiped and ends within this many dp of where it
/// began is a tap. Between this and `SWIPE_DP` it does nothing.
pub const TAP_SLOP_DP: f32 = 8.0;
/// The pause button's side in dp. 48 dp is Android's minimum touch target.
pub const PAUSE_BUTTON_DP: f32 = 48.0;
/// The gap between the pause button and the screen's top-right corner, in
/// dp. That corner is clear of the board on wide phones.
pub const PAUSE_MARGIN_DP: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Started,
    Moved,
    Ended,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Swipe(Dir),
    /// A tap anywhere but the pause button.
    Tap,
    /// A tap on the pause button.
    Pause,
}

/// How much of the top of the screen the pause button and its margins
/// take, in touch pixels. A board turned for portrait starts below it.
pub fn pause_band(px_per_dp: f32) -> f32 {
    (PAUSE_BUTTON_DP + PAUSE_MARGIN_DP * 2.0) * px_per_dp
}

/// Where the pause button sits on a screen of `size`, in touch pixels.
pub fn pause_button(size: Vec2, px_per_dp: f32) -> Rect {
    let side = PAUSE_BUTTON_DP * px_per_dp;
    let margin = PAUSE_MARGIN_DP * px_per_dp;
    Rect::new(size.x - margin - side, margin, side, side)
}

/// The finger being followed.
struct Track {
    id: u64,
    /// Where it touched down, for telling taps apart.
    start: Vec2,
    /// Where the next swipe is measured from.
    anchor: Vec2,
    swiped: bool,
}

impl Track {
    fn new(id: u64, at: Vec2) -> Self {
        Self {
            id,
            start: at,
            anchor: at,
            swiped: false,
        }
    }

    /// A swipe once the finger is `threshold` from the anchor along either
    /// axis. A diagonal goes to its larger axis.
    fn swipe(&mut self, at: Vec2, threshold: f32) -> Option<Gesture> {
        let d = at - self.anchor;
        if d.x.abs().max(d.y.abs()) < threshold {
            return None;
        }
        let dir = if d.x.abs() >= d.y.abs() {
            if d.x > 0.0 {
                Dir::Right
            } else {
                Dir::Left
            }
        } else if d.y > 0.0 {
            Dir::Down
        } else {
            Dir::Up
        };
        self.anchor = at;
        self.swiped = true;
        Some(Gesture::Swipe(dir))
    }
}

/// Follows one finger at a time; others are ignored until it lifts.
pub struct Touch {
    px_per_dp: f32,
    track: Option<Track>,
}

impl Touch {
    pub fn new(px_per_dp: f32) -> Self {
        Self {
            px_per_dp,
            track: None,
        }
    }

    /// One touch update. `pause_button` is the button's rect while it is
    /// shown. macroquad keeps only a touch's latest phase each frame, so a
    /// move with no start begins a track, and an end with no start is a
    /// tap that began and ended within one frame.
    pub fn feed(
        &mut self,
        id: u64,
        phase: Phase,
        at: Vec2,
        pause_button: Option<Rect>,
    ) -> Option<Gesture> {
        let threshold = SWIPE_DP * self.px_per_dp;
        match phase {
            Phase::Started | Phase::Moved if self.track.is_none() => {
                self.track = Some(Track::new(id, at));
                None
            }
            Phase::Started => None,
            Phase::Moved => self
                .track
                .as_mut()
                .filter(|t| t.id == id)?
                .swipe(at, threshold),
            Phase::Ended => match self.track.take_if(|t| t.id == id) {
                Some(mut track) => {
                    let swipe = track.swipe(at, threshold);
                    if swipe.is_some() || track.swiped {
                        swipe
                    } else if at.distance(track.start) <= TAP_SLOP_DP * self.px_per_dp {
                        Some(tap(track.start, at, pause_button))
                    } else {
                        None
                    }
                }
                None if self.track.is_none() => Some(tap(at, at, pause_button)),
                None => None,
            },
            Phase::Cancelled => {
                self.track.take_if(|t| t.id == id);
                None
            }
        }
    }
}

/// A tap that began and ended on the pause button presses it.
fn tap(start: Vec2, end: Vec2, pause_button: Option<Rect>) -> Gesture {
    match pause_button {
        Some(r) if r.contains(start) && r.contains(end) => Gesture::Pause,
        _ => Gesture::Tap,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::math::vec2;

    /// The screen size the tests use, in touch pixels: a 20:9 phone.
    const SCREEN: Vec2 = vec2(2400.0, 1080.0);

    /// A phone at density 2.5, so a swipe is 35 px and the tap slop 20 px.
    const DENSITY: f32 = 2.5;

    /// Feed one finger's path: down at the first point, moves through the
    /// middle, up at the last. Returns every gesture it made.
    fn drag(touch: &mut Touch, path: &[Vec2], button: Option<Rect>) -> Vec<Gesture> {
        let (first, rest) = path.split_first().unwrap();
        let mut out = Vec::new();
        out.extend(touch.feed(1, Phase::Started, *first, button));
        for (i, &at) in rest.iter().enumerate() {
            let phase = if i + 1 == rest.len() {
                Phase::Ended
            } else {
                Phase::Moved
            };
            out.extend(touch.feed(1, phase, at, button));
        }
        out
    }

    fn swipes(path: &[Vec2]) -> Vec<Gesture> {
        drag(&mut Touch::new(DENSITY), path, None)
    }

    #[test]
    fn a_swipe_in_each_direction() {
        let o = vec2(1000.0, 500.0);
        let cases = [
            (vec2(60.0, 0.0), Dir::Right),
            (vec2(-60.0, 0.0), Dir::Left),
            (vec2(0.0, 60.0), Dir::Down),
            (vec2(0.0, -60.0), Dir::Up),
        ];
        for (d, dir) in cases {
            assert_eq!(swipes(&[o, o + d / 2.0, o + d]), [Gesture::Swipe(dir)]);
        }
    }

    #[test]
    fn a_swipe_fires_while_the_finger_is_still_down() {
        let mut touch = Touch::new(DENSITY);
        let o = vec2(1000.0, 500.0);
        assert_eq!(touch.feed(1, Phase::Started, o, None), None);
        assert_eq!(
            touch.feed(1, Phase::Moved, o + vec2(61.0, 0.0), None),
            Some(Gesture::Swipe(Dir::Right))
        );
        assert_eq!(touch.feed(1, Phase::Ended, o + vec2(70.0, 0.0), None), None);
    }

    #[test]
    fn the_threshold_scales_with_density() {
        let o = vec2(1000.0, 500.0);
        let path = [o, o + vec2(30.0, 0.0)];
        // 30 px is 30 dp at density 1 but only 12 dp at density 2.5.
        assert_eq!(
            drag(&mut Touch::new(1.0), &path, None),
            [Gesture::Swipe(Dir::Right)]
        );
        assert_eq!(drag(&mut Touch::new(DENSITY), &path, None), []);
    }

    #[test]
    fn a_too_short_movement_is_ignored() {
        let o = vec2(1000.0, 500.0);
        // Past the tap slop (20 px) but short of a swipe (35 px).
        assert_eq!(swipes(&[o, o + vec2(15.0, 0.0), o + vec2(28.0, 0.0)]), []);
    }

    #[test]
    fn two_turns_chain_in_one_drag() {
        let o = vec2(1000.0, 500.0);
        let path = [
            o,
            o + vec2(70.0, 0.0),
            o + vec2(75.0, -30.0),
            o + vec2(75.0, -70.0),
        ];
        assert_eq!(
            swipes(&path),
            [Gesture::Swipe(Dir::Right), Gesture::Swipe(Dir::Up)]
        );
    }

    #[test]
    fn a_tap_is_not_a_swipe() {
        let o = vec2(1000.0, 500.0);
        assert_eq!(swipes(&[o, o + vec2(3.0, 2.0)]), [Gesture::Tap]);
    }

    #[test]
    fn a_tap_within_one_frame_still_counts() {
        let mut touch = Touch::new(DENSITY);
        let at = vec2(1000.0, 500.0);
        assert_eq!(touch.feed(7, Phase::Ended, at, None), Some(Gesture::Tap));
    }

    #[test]
    fn a_diagonal_goes_to_its_larger_axis() {
        let o = vec2(1000.0, 500.0);
        assert_eq!(
            swipes(&[o, o + vec2(70.0, 40.0)]),
            [Gesture::Swipe(Dir::Right)]
        );
        assert_eq!(
            swipes(&[o, o + vec2(-30.0, -65.0)]),
            [Gesture::Swipe(Dir::Up)]
        );
    }

    #[test]
    fn a_second_finger_is_ignored() {
        let mut touch = Touch::new(DENSITY);
        let o = vec2(1000.0, 500.0);
        touch.feed(1, Phase::Started, o, None);
        touch.feed(2, Phase::Started, o + vec2(200.0, 0.0), None);
        assert_eq!(
            touch.feed(2, Phase::Moved, o + vec2(400.0, 0.0), None),
            None
        );
        assert_eq!(
            touch.feed(2, Phase::Ended, o + vec2(400.0, 0.0), None),
            None
        );
        assert_eq!(touch.feed(1, Phase::Ended, o, None), Some(Gesture::Tap));
    }

    #[test]
    fn a_cancelled_touch_does_nothing() {
        let mut touch = Touch::new(DENSITY);
        let o = vec2(1000.0, 500.0);
        touch.feed(1, Phase::Started, o, None);
        assert_eq!(touch.feed(1, Phase::Cancelled, o, None), None);
    }

    #[test]
    fn the_pause_button_sits_in_the_top_right_corner() {
        let r = pause_button(SCREEN, DENSITY);
        assert_eq!(r, Rect::new(2400.0 - 30.0 - 120.0, 30.0, 120.0, 120.0));
    }

    #[test]
    fn a_tap_on_the_pause_button_pauses() {
        let button = Some(pause_button(SCREEN, DENSITY));
        let inside = vec2(2300.0, 90.0);
        let outside = vec2(2200.0, 90.0);
        let edge = vec2(2250.0, 30.0);
        let mut touch = Touch::new(DENSITY);
        assert_eq!(
            drag(&mut touch, &[inside, inside], button),
            [Gesture::Pause]
        );
        assert_eq!(drag(&mut touch, &[edge, edge], button), [Gesture::Pause]);
        assert_eq!(
            drag(&mut touch, &[outside, outside], button),
            [Gesture::Tap]
        );
        // Sliding off the button before lifting doesn't press it.
        let off = vec2(2245.0, 90.0);
        assert_eq!(
            drag(&mut touch, &[inside - vec2(40.0, 0.0), off], button),
            [Gesture::Tap]
        );
        // With the button hidden, the same spot is a plain tap.
        assert_eq!(drag(&mut touch, &[inside, inside], None), [Gesture::Tap]);
    }

    #[test]
    fn a_swipe_starting_on_the_pause_button_still_turns() {
        let button = Some(pause_button(SCREEN, DENSITY));
        let inside = vec2(2300.0, 90.0);
        assert_eq!(
            drag(
                &mut Touch::new(DENSITY),
                &[inside, inside + vec2(0.0, 90.0)],
                button
            ),
            [Gesture::Swipe(Dir::Down)]
        );
    }
}
