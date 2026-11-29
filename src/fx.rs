//! Effects that answer what happened in the game: chips knocked out of the
//! floor when the serpent eats, a points popup, a crack running from the
//! collision when it dies, a shake, and a flash on the speed numeral.
//!
//! Effects are driven only by core events and never feed back into the
//! game. Positions are kept in cell units and turned into pixels when drawn,
//! so they follow the window size. There is deliberately no ambient motion.

use std::f32::consts::TAU;

use macroquad::prelude::*;
use viper::core::food::FoodKind;
use viper::core::game::Event;
use viper::core::grid::{Pos, HEIGHT, WIDTH};

use crate::pickups;
use crate::render::{shade, with_alpha, Layout, CARRARA, INK};

const CHIPS_ON_EAT: usize = 12;
const CHIP_LIFE: f32 = 0.5;
const POPUP_LIFE: f32 = 0.8;
/// How fast a popup rises, in cells a second.
const POPUP_RISE: f32 = 1.1;
/// Seconds for the crack to run its full length.
const CRACK_RUN: f32 = 0.45;
const SHAKE_DECAY: f32 = 1.6;
/// Largest shake offset, in cells, at full trauma.
const SHAKE_MAX: f32 = 0.35;
const SPEED_FLASH: f32 = 1.2;

struct Chip {
    pos: Vec2,
    vel: Vec2,
    size: f32,
    spin: f32,
    angle: f32,
    life: f32,
    color: Color,
}

struct Popup {
    pos: Vec2,
    text: String,
    life: f32,
}

/// A crack: line segments in cell units, each with the distance along its
/// branch where it starts, so it can grow outward from the impact.
struct Crack {
    segments: Vec<(Vec2, Vec2, f32)>,
    age: f32,
}

pub struct Fx {
    chips: Vec<Chip>,
    popups: Vec<Popup>,
    crack: Option<Crack>,
    trauma: f32,
    time: f32,
    speed_flash: f32,
    rng: u32,
    reduced_motion: bool,
}

impl Fx {
    pub fn new(reduced_motion: bool) -> Self {
        Self {
            chips: Vec::new(),
            popups: Vec::new(),
            crack: None,
            trauma: 0.0,
            time: 0.0,
            speed_flash: 0.0,
            rng: 0x2F6E_2B1D,
            reduced_motion,
        }
    }

    pub fn set_reduced_motion(&mut self, on: bool) {
        self.reduced_motion = on;
    }

    fn rand(&mut self) -> f32 {
        // xorshift32
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.rand()
    }

    pub fn handle(&mut self, event: &Event) {
        match *event {
            Event::Ate { kind, pos, points } => {
                self.chip_burst(pos, kind);
                self.popups.push(Popup {
                    pos: cell_center(pos),
                    text: format!("+{points}"),
                    life: POPUP_LIFE,
                });
                if kind == FoodKind::Laurel {
                    self.trauma = (self.trauma + 0.25).min(1.0);
                }
            }
            Event::SpeedUp(_) => self.speed_flash = SPEED_FLASH,
            Event::Died { at } => {
                self.crack = Some(self.make_crack(at));
                self.trauma = (self.trauma + 0.7).min(1.0);
            }
            Event::Restarted => self.clear(),
            _ => {}
        }
    }

    /// Forget everything, for a new run or a trip to the menu.
    pub fn clear(&mut self) {
        self.chips.clear();
        self.popups.clear();
        self.crack = None;
        self.trauma = 0.0;
        self.speed_flash = 0.0;
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        self.trauma = (self.trauma - SHAKE_DECAY * dt).max(0.0);
        self.speed_flash = (self.speed_flash - dt).max(0.0);
        for chip in &mut self.chips {
            chip.life -= dt;
            chip.pos += chip.vel * dt;
            chip.vel *= (1.0 - 5.0 * dt).max(0.0);
            chip.angle += chip.spin * dt;
        }
        self.chips.retain(|c| c.life > 0.0);
        for popup in &mut self.popups {
            popup.life -= dt;
        }
        self.popups.retain(|p| p.life > 0.0);
        if let Some(crack) = &mut self.crack {
            crack.age += dt;
        }
    }

    /// Screen offset in pixels for this frame's shake.
    pub fn shake(&self, cell: f32) -> Vec2 {
        if self.reduced_motion || self.trauma <= 0.0 {
            return Vec2::ZERO;
        }
        // Sums of sines rather than noise: it rattles without jumping.
        let t = self.time;
        let amount = self.trauma * self.trauma * SHAKE_MAX * cell;
        let x = (t * 47.0).sin() * 0.6 + (t * 83.0).sin() * 0.4;
        let y = (t * 59.0).sin() * 0.6 + (t * 97.0).cos() * 0.4;
        vec2(x, y) * amount
    }

    /// 0..1 while the speed numeral should glow after a speed-up.
    pub fn speed_flash(&self) -> f32 {
        (self.speed_flash / SPEED_FLASH).clamp(0.0, 1.0)
    }

    fn chip_burst(&mut self, pos: Pos, kind: FoodKind) {
        let origin = cell_center(pos);
        let color = pickup_color(kind);
        for i in 0..CHIPS_ON_EAT {
            let angle = i as f32 / CHIPS_ON_EAT as f32 * TAU + self.range(-0.3, 0.3);
            let speed = self.range(3.0, 6.5);
            let life = CHIP_LIFE * self.range(0.6, 1.0);
            let size = self.range(0.1, 0.2);
            let spin = self.range(-9.0, 9.0);
            self.chips.push(Chip {
                pos: origin,
                vel: vec2(angle.cos(), angle.sin()) * speed,
                size,
                spin,
                angle: 0.0,
                life,
                color: if i % 3 == 0 { CARRARA } else { color },
            });
        }
    }

    /// Three jagged branches from the impact, each forking now and then,
    /// kept inside the panel.
    fn make_crack(&mut self, at: Pos) -> Crack {
        let origin = cell_center(at);
        let mut segments = Vec::new();
        let start = self.range(0.0, TAU);
        for b in 0..3 {
            let angle = start + b as f32 * TAU / 3.0 + self.range(-0.4, 0.4);
            let steps = self.range(6.0, 9.0) as usize;
            self.branch(origin, angle, 0.0, steps, &mut segments, true);
        }
        Crack { segments, age: 0.0 }
    }

    fn branch(
        &mut self,
        mut from: Vec2,
        mut angle: f32,
        mut dist: f32,
        steps: usize,
        out: &mut Vec<(Vec2, Vec2, f32)>,
        may_fork: bool,
    ) {
        let bounds = (
            vec2(0.1, 0.1),
            vec2(WIDTH as f32 - 0.1, HEIGHT as f32 - 0.1),
        );
        for _ in 0..steps {
            angle += self.range(-0.6, 0.6);
            let len = self.range(0.45, 1.0);
            let to = (from + vec2(angle.cos(), angle.sin()) * len).clamp(bounds.0, bounds.1);
            out.push((from, to, dist));
            dist += len;
            if may_fork && self.rand() < 0.22 {
                let side = if self.rand() < 0.5 { -0.9 } else { 0.9 };
                let n = self.range(2.0, 4.0) as usize;
                self.branch(to, angle + side, dist, n, out, false);
            }
            from = to;
        }
    }

    /// The crack, under the chips and popups.
    pub fn draw_crack(&self, l: &Layout) {
        let Some(crack) = &self.crack else { return };
        let c = l.cell;
        let reach = if self.reduced_motion {
            f32::INFINITY
        } else {
            crack.age / CRACK_RUN * 7.0
        };
        let to_px = |p: Vec2| l.to_px(p);
        let width = (c * 0.1).max(1.5);
        for &(a, b, d0) in &crack.segments {
            if d0 >= reach {
                continue;
            }
            let len = a.distance(b).max(1e-3);
            let shown = ((reach - d0) / len).min(1.0);
            let end = a.lerp(b, shown);
            let (pa, pb) = (to_px(a), to_px(end));
            // A pale lip on one side reads as a broken edge.
            let lip = vec2(0.0, width * 0.6);
            draw_line(
                pa.x + lip.x,
                pa.y + lip.y,
                pb.x + lip.x,
                pb.y + lip.y,
                width * 0.7,
                shade(CARRARA, 1.1),
            );
            draw_line(pa.x, pa.y, pb.x, pb.y, width, INK);
        }
    }

    pub fn draw_particles(&self, l: &Layout, text: impl Fn(&str, Vec2, f32, Color)) {
        let c = l.cell;
        for chip in &self.chips {
            let k = (chip.life / CHIP_LIFE).clamp(0.0, 1.0);
            let s = chip.size * c * (0.4 + 0.6 * k);
            let p = l.to_px(chip.pos);
            draw_poly(
                p.x,
                p.y,
                4,
                s,
                chip.angle.to_degrees(),
                with_alpha(chip.color, k.sqrt()),
            );
        }
        for popup in &self.popups {
            let k = (popup.life / POPUP_LIFE).clamp(0.0, 1.0);
            // It rises up the screen, whichever way the board is turned.
            let rise = (POPUP_LIFE - popup.life) * POPUP_RISE * c;
            let p = l.to_px(popup.pos) - vec2(0.0, rise);
            text(&popup.text, p, k, INK);
        }
    }
}

fn cell_center(p: Pos) -> Vec2 {
    vec2(p.x as f32 + 0.5, p.y as f32 + 0.5)
}

fn pickup_color(kind: FoodKind) -> Color {
    match kind {
        FoodKind::Egg => pickups::EGG,
        FoodKind::Fig => pickups::FIG,
        FoodKind::Grapes => pickups::GRAPES,
        FoodKind::Pomegranate => pickups::POMEGRANATE,
        FoodKind::Fish => pickups::FISH,
        FoodKind::Amphora => pickups::AMPHORA,
        FoodKind::Aureus => pickups::AUREUS,
        FoodKind::Laurel => pickups::LAUREL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crack_stays_inside_the_panel() {
        let mut fx = Fx::new(false);
        for (x, y) in [(0, 0), (49, 21), (25, 10), (1, 20)] {
            let crack = fx.make_crack(Pos::new(x, y));
            assert!(!crack.segments.is_empty());
            for (a, b, _) in crack.segments {
                for p in [a, b] {
                    assert!((0.0..=WIDTH as f32).contains(&p.x), "{p:?}");
                    assert!((0.0..=HEIGHT as f32).contains(&p.y), "{p:?}");
                }
            }
        }
    }

    #[test]
    fn effects_fade_out_and_restart_clears_them() {
        let mut fx = Fx::new(false);
        fx.handle(&Event::Ate {
            kind: FoodKind::Laurel,
            pos: Pos::new(5, 5),
            points: 15,
        });
        fx.handle(&Event::SpeedUp(2));
        assert_eq!(fx.chips.len(), CHIPS_ON_EAT);
        assert!(fx.speed_flash() > 0.0);
        for _ in 0..120 {
            fx.update(1.0 / 60.0);
        }
        assert!(fx.chips.is_empty());
        assert!(fx.popups.is_empty());
        assert_eq!(fx.speed_flash(), 0.0);
        assert_eq!(fx.shake(20.0), Vec2::ZERO);

        fx.handle(&Event::Died { at: Pos::new(5, 5) });
        assert!(fx.crack.is_some());
        fx.handle(&Event::Restarted);
        assert!(fx.crack.is_none());
    }

    #[test]
    fn reduced_motion_never_shakes() {
        let mut fx = Fx::new(true);
        fx.handle(&Event::Died { at: Pos::new(5, 5) });
        fx.update(0.01);
        assert_eq!(fx.shake(20.0), Vec2::ZERO);
    }
}
