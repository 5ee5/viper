//! The eight pickups, drawn so they differ by silhouette first and colour
//! second. Every shape gets an ink edge, because several of the colours
//! are close in brightness to the marble they sit on.
//!
//! Each shape is described once as a function of `grow`: drawn first grown
//! by the edge width in ink, then at its true size in its own colours.

use std::f32::consts::TAU;

use macroquad::prelude::*;
use viper::core::food::FoodKind;

use crate::render::{shade, INK, OCHRE};

pub const EGG: Color = hex(0xEDE6D2);
pub const FIG: Color = hex(0x6B3B78);
pub const GRAPES: Color = hex(0x7FA33A);
pub const POMEGRANATE: Color = hex(0xB3302A);
pub const FISH: Color = hex(0x3E6F9E);
pub const AMPHORA: Color = hex(0xB25E36);
pub const AUREUS: Color = hex(0xD9A23A);
pub const LAUREL: Color = hex(0x2E6B3A);
const STEM: Color = hex(0x5A4530);

const fn hex(rgb: u32) -> Color {
    Color::new(
        ((rgb >> 16) & 0xFF) as f32 / 255.0,
        ((rgb >> 8) & 0xFF) as f32 / 255.0,
        (rgb & 0xFF) as f32 / 255.0,
        1.0,
    )
}

/// Draw `kind` centred on `center`, sized for a cell of `cell` pixels.
pub fn draw(kind: FoodKind, center: Vec2, cell: f32) {
    let edge = (cell * 0.06).max(1.0);
    let p = Pen { center, cell };
    let shape: fn(&Pen, f32, bool) = match kind {
        FoodKind::Egg => egg,
        FoodKind::Fig => fig,
        FoodKind::Grapes => grapes,
        FoodKind::Pomegranate => pomegranate,
        FoodKind::Fish => fish,
        FoodKind::Amphora => amphora,
        FoodKind::Aureus => aureus,
        FoodKind::Laurel => laurel,
    };
    shape(&p, edge, true);
    shape(&p, 0.0, false);
}

/// Drawing in cell units around a centre, +y down.
struct Pen {
    center: Vec2,
    cell: f32,
}

impl Pen {
    fn at(&self, u: f32, v: f32) -> Vec2 {
        self.center + vec2(u, v) * self.cell
    }

    fn circle(&self, u: f32, v: f32, r: f32, grow: f32, color: Color) {
        let c = self.at(u, v);
        draw_circle(c.x, c.y, r * self.cell + grow, color);
    }

    /// An ellipse at `(u, v)` with radii `(rx, ry)`, turned `deg` clockwise.
    fn ellipse(&self, (u, v): (f32, f32), (rx, ry): (f32, f32), deg: f32, grow: f32, color: Color) {
        let c = self.at(u, v);
        draw_ellipse(
            c.x,
            c.y,
            rx * self.cell + grow,
            ry * self.cell + grow,
            deg,
            color,
        );
    }

    fn tri(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32), grow: f32, color: Color) {
        let (a, b, c) = (self.at(a.0, a.1), self.at(b.0, b.1), self.at(c.0, c.1));
        if grow > 0.0 {
            // Push each corner out from the middle for the edge pass.
            let mid = (a + b + c) / 3.0;
            let out = |p: Vec2| p + (p - mid).normalize_or_zero() * grow * 1.6;
            draw_triangle(out(a), out(b), out(c), color);
        } else {
            draw_triangle(a, b, c, color);
        }
    }

    fn line(&self, a: (f32, f32), b: (f32, f32), w: f32, grow: f32, color: Color) {
        let (a, b) = (self.at(a.0, a.1), self.at(b.0, b.1));
        draw_line(a.x, a.y, b.x, b.y, w * self.cell + grow * 2.0, color);
    }

    fn rect(&self, u: f32, v: f32, w: f32, h: f32, grow: f32, color: Color) {
        let a = self.at(u, v);
        draw_rectangle(
            a.x - grow,
            a.y - grow,
            w * self.cell + grow * 2.0,
            h * self.cell + grow * 2.0,
            color,
        );
    }
}

/// Edge colour on the outline pass, the given colour otherwise.
fn ink_or(edge: bool, color: Color) -> Color {
    if edge {
        INK
    } else {
        color
    }
}

/// 1 point: an upright ivory oval with a soft highlight.
fn egg(p: &Pen, g: f32, edge: bool) {
    p.ellipse((0.0, 0.04), (0.27, 0.36), 0.0, g, ink_or(edge, EGG));
    if !edge {
        p.ellipse((-0.08, -0.1), (0.07, 0.11), 20.0, 0.0, shade(EGG, 1.06));
    }
}

/// 3 points: a purple teardrop hanging from a short stem.
fn fig(p: &Pen, g: f32, edge: bool) {
    let c = ink_or(edge, FIG);
    p.circle(0.0, 0.1, 0.29, g, c);
    p.tri((-0.24, -0.02), (0.24, -0.02), (0.0, -0.36), g, c);
    p.line((0.0, -0.34), (0.06, -0.44), 0.07, g, ink_or(edge, STEM));
    if !edge {
        p.ellipse((0.0, 0.2), (0.08, 0.05), 0.0, 0.0, shade(FIG, 0.75));
    }
}

/// 5 points: an inverted triangle of green grapes under a stem.
fn grapes(p: &Pen, g: f32, edge: bool) {
    p.line((0.0, -0.3), (0.04, -0.44), 0.06, g, ink_or(edge, STEM));
    let berries = [
        (-0.22, -0.16),
        (0.0, -0.16),
        (0.22, -0.16),
        (-0.11, 0.04),
        (0.11, 0.04),
        (0.0, 0.24),
    ];
    for (u, v) in berries {
        p.circle(u, v, 0.125, g, ink_or(edge, GRAPES));
    }
    if !edge {
        for (u, v) in berries {
            p.circle(u - 0.04, v - 0.04, 0.035, 0.0, shade(GRAPES, 1.25));
        }
    }
}

/// 7 points: a round red fruit with its pointed crown.
fn pomegranate(p: &Pen, g: f32, edge: bool) {
    let c = ink_or(edge, POMEGRANATE);
    p.circle(0.0, 0.07, 0.32, g, c);
    for u in [-0.11, 0.0, 0.11] {
        p.tri((u - 0.07, -0.2), (u + 0.07, -0.2), (u, -0.42), g, c);
    }
    if !edge {
        p.circle(-0.1, -0.02, 0.06, 0.0, shade(POMEGRANATE, 1.25));
    }
}

/// 9 points: a fish swimming left, with a forked tail.
fn fish(p: &Pen, g: f32, edge: bool) {
    let c = ink_or(edge, FISH);
    p.ellipse((-0.06, 0.0), (0.3, 0.17), 0.0, g, c);
    p.tri((0.18, 0.0), (0.44, -0.22), (0.44, 0.22), g, c);
    if !edge {
        p.circle(-0.22, -0.04, 0.04, 0.0, INK);
        p.line((0.0, -0.12), (0.0, 0.12), 0.035, 0.0, shade(FISH, 0.75));
    }
}

/// 11 points: an amphora, with neck, lip, two handles and a pointed foot.
fn amphora(p: &Pen, g: f32, edge: bool) {
    let c = ink_or(edge, AMPHORA);
    p.line((-0.08, -0.24), (-0.2, -0.06), 0.05, g, c);
    p.line((0.08, -0.24), (0.2, -0.06), 0.05, g, c);
    p.ellipse((0.0, 0.06), (0.21, 0.25), 0.0, g, c);
    p.rect(-0.07, -0.34, 0.14, 0.2, g, c);
    p.rect(-0.12, -0.4, 0.24, 0.07, g, c);
    p.tri((-0.1, 0.26), (0.1, 0.26), (0.0, 0.44), g, c);
    if !edge {
        p.line(
            (-0.18, 0.02),
            (0.18, 0.02),
            0.035,
            0.0,
            shade(AMPHORA, 0.72),
        );
    }
}

/// 13 points: a gold coin with a raised rim and a profile bust.
fn aureus(p: &Pen, g: f32, edge: bool) {
    p.circle(0.0, 0.0, 0.37, g, ink_or(edge, AUREUS));
    if !edge {
        let center = p.at(0.0, 0.0);
        draw_circle_lines(
            center.x,
            center.y,
            p.cell * 0.29,
            p.cell * 0.04,
            shade(AUREUS, 0.78),
        );
        // A tiny bust: head and shoulders.
        p.circle(0.02, -0.06, 0.09, 0.0, shade(OCHRE, 0.85));
        p.ellipse((0.0, 0.13), (0.15, 0.07), 0.0, 0.0, shade(OCHRE, 0.85));
    }
}

/// 15 points: a laurel wreath, a ring of leaves open at the bottom, with
/// two gold berries.
fn laurel(p: &Pen, g: f32, edge: bool) {
    let leaves = 11;
    let r = 0.29;
    for i in 0..leaves {
        // Leave a gap at the bottom, where the ribbon ties it.
        let t = 0.62 + (i as f32 / (leaves - 1) as f32) * (TAU - 1.24);
        let a = t + TAU / 4.0;
        let (u, v) = (r * a.cos(), r * a.sin());
        let deg = (a + TAU / 4.0).to_degrees();
        p.ellipse((u, v), (0.11, 0.055), deg, g, ink_or(edge, LAUREL));
    }
    if !edge {
        p.circle(-0.08, 0.31, 0.045, 0.0, OCHRE);
        p.circle(0.08, 0.31, 0.045, 0.0, OCHRE);
    }
}
