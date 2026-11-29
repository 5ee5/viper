//! All drawing. The layout is recomputed from the window size every frame,
//! so resizing just works.
//!
//! The look is a Roman floor mosaic: every cell is a stone tessera set in
//! grout, the outer ring is a brick meander band the serpent slips under to
//! wrap, and the serpent is laid in slate and ochre with a shaped head
//! piece. See `docs/DESIGN.md`.

use macroquad::prelude::*;
use viper::core::food::FoodKind;
use viper::core::game::{Difficulty, EndCause, Event, Game, Phase};
use viper::core::grid::{Dir, Pos, HEIGHT, WIDTH};

use crate::fx::Fx;
use crate::pickups;
use crate::Screen;

// Tokens (docs/DESIGN.md).
/// The floor around the panel; carved text sits on it.
pub const FLOOR: Color = hex(0x57534D);
/// The mortar between tesserae.
pub const GROUT: Color = hex(0x6E6A64);
/// Empty tesserae: a cool marble, not cream.
pub const CARRARA: Color = hex(0xD6D8D3);
/// The serpent's back.
pub const SLATE: Color = hex(0x3D4950);
/// The serpent's diamond markings and the gold pickups.
pub const OCHRE: Color = hex(0xC38A2C);
/// The meander frame band.
pub const BRICK: Color = hex(0x9E3F2B);
/// Text and outlines on marble.
pub const INK: Color = hex(0x26221F);

const fn hex(rgb: u32) -> Color {
    Color::new(
        ((rgb >> 16) & 0xFF) as f32 / 255.0,
        ((rgb >> 8) & 0xFF) as f32 / 255.0,
        (rgb & 0xFF) as f32 / 255.0,
        1.0,
    )
}

/// Scale a colour's brightness, keeping its alpha.
pub fn shade(c: Color, f: f32) -> Color {
    Color::new(
        (c.r * f).clamp(0.0, 1.0),
        (c.g * f).clamp(0.0, 1.0),
        (c.b * f).clamp(0.0, 1.0),
        c.a,
    )
}

/// Blend from `a` to `b` by `t` (0..1).
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

/// A stable 0..1 value per cell, so each stone keeps its own tone.
pub fn cell_noise(x: i32, y: i32, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ salt;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    h as f32 / u32::MAX as f32
}

/// Roman numerals for the speed level.
pub fn roman(mut n: u32) -> String {
    const TABLE: [(u32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (value, digits) in TABLE {
        while n >= value {
            out.push_str(digits);
            n -= value;
        }
    }
    out
}

/// Ease in and out over 0..1.
fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

const BOLD_FONTS: [&str; 2] = [
    "/usr/share/fonts/urw-fonts/P052-Bold.ttf",
    "/usr/share/fonts/liberation-fonts/LiberationSerif-Bold.ttf",
];
const REGULAR_FONTS: [&str; 2] = [
    "/usr/share/fonts/urw-fonts/P052-Roman.ttf",
    "/usr/share/fonts/liberation-fonts/LiberationSerif-Regular.ttf",
];

fn load_font(paths: &[&str]) -> Option<Font> {
    paths.iter().find_map(|path| {
        let bytes = std::fs::read(path).ok()?;
        load_ttf_font_from_bytes(&bytes).ok()
    })
}

/// Bold for the title, numbers and headlines; regular for labels and help.
/// Missing fonts fall back to macroquad's built-in one.
pub struct Fonts {
    bold: Option<Font>,
    regular: Option<Font>,
}

impl Fonts {
    pub fn load() -> Self {
        Self {
            bold: load_font(&BOLD_FONTS),
            regular: load_font(&REGULAR_FONTS),
        }
    }

    fn get(&self, bold: bool) -> Option<&Font> {
        if bold {
            self.bold.as_ref().or(self.regular.as_ref())
        } else {
            self.regular.as_ref().or(self.bold.as_ref())
        }
    }
}

/// The type scale (Bringhurst's 18/24/36/48 steps), relative to the cell.
#[derive(Clone, Copy)]
struct Type {
    t18: f32,
    t24: f32,
    t36: f32,
    t48: f32,
}

pub struct Layout {
    pub cell: f32,
    pub origin: Vec2,
    pub board: Vec2,
    ty: Type,
}

impl Layout {
    pub fn compute(offset: Vec2) -> Self {
        let (sw, sh) = (screen_width(), screen_height());
        let cell = (sw / 54.0).min(sh * 0.74 / HEIGHT as f32).floor().max(8.0);
        let board = vec2(cell * WIDTH as f32, cell * HEIGHT as f32);
        let strip = cell * 4.6;
        let origin = vec2(
            ((sw - board.x) / 2.0).floor(),
            ((sh - board.y - strip) / 2.0).max(cell * 0.5).floor(),
        ) + offset;
        let unit = cell / 24.0;
        let ty = Type {
            t18: 18.0 * unit,
            t24: 24.0 * unit,
            t36: 36.0 * unit,
            t48: 48.0 * unit,
        };
        Self {
            cell,
            origin,
            board,
            ty,
        }
    }

    pub fn cell_at(&self, p: Pos) -> Vec2 {
        self.origin + vec2(p.x as f32, p.y as f32) * self.cell
    }

    pub fn center_of(&self, p: Pos) -> Vec2 {
        self.cell_at(p) + Vec2::splat(self.cell / 2.0)
    }

    fn bottom(&self) -> f32 {
        self.origin.y + self.board.y
    }

    fn center(&self) -> Vec2 {
        self.origin + self.board / 2.0
    }
}

pub struct Renderer {
    fonts: Fonts,
    fx: Fx,
    reduced_motion: bool,
}

impl Renderer {
    pub fn new(fonts: Fonts, reduced_motion: bool) -> Self {
        Self {
            fonts,
            fx: Fx::new(reduced_motion),
            reduced_motion,
        }
    }

    pub fn handle(&mut self, events: &[Event]) {
        for event in events {
            self.fx.handle(event);
        }
    }

    pub fn draw(&mut self, screen: &Screen, best: u32, dt: f64) {
        clear_background(FLOOR);
        self.fx.update(dt as f32);
        let still = Layout::compute(Vec2::ZERO);
        match screen {
            Screen::Menu { selected } => {
                self.fx.clear();
                self.draw_menu(&still, *selected, best);
            }
            Screen::Play(game) => {
                let l = Layout::compute(self.fx.shake(still.cell));
                draw_panel(&l);
                if let Some(food) = game.food() {
                    pickups::draw(food.kind, l.center_of(food.pos), l.cell);
                }
                self.draw_serpent(&l, game);
                self.fx.draw_crack(&l);
                draw_frame_strokes(&l, true);
                let t24 = l.ty.t24;
                self.fx.draw_particles(&l, |s, at, k, color| {
                    self.centered(s, at.x, at.y, t24, with_alpha(color, k), true);
                });
                self.draw_strip(&l, game);
                match game.phase() {
                    Phase::Paused => self.draw_paused(&l),
                    Phase::Over => self.draw_results(&l, game),
                    _ => {}
                }
            }
        }
    }

    // ---------------------------------------------------------------- text

    fn measure(&self, s: &str, size: f32, bold: bool) -> f32 {
        let dpi = screen_dpi_scale();
        let px = (size * dpi).round().max(1.0) as u16;
        measure_text(s, self.fonts.get(bold), px, 1.0 / dpi).width
    }

    /// Draw text with its baseline at `y` and return its width.
    fn text(&self, s: &str, x: f32, y: f32, size: f32, color: Color, bold: bool) -> f32 {
        let dpi = screen_dpi_scale();
        let params = TextParams {
            font: self.fonts.get(bold),
            font_size: (size * dpi).round().max(1.0) as u16,
            font_scale: 1.0 / dpi,
            color,
            ..Default::default()
        };
        draw_text_ex(s, x.round(), y.round(), params).width
    }

    /// Text cut into the floor: a dark lip above, the face below it.
    fn carved(&self, s: &str, x: f32, y: f32, size: f32, color: Color, bold: bool) -> f32 {
        let lip = (size / 18.0).max(1.0);
        self.text(s, x, y - lip, size, shade(FLOOR, 0.55), bold);
        self.text(s, x, y, size, color, bold)
    }

    fn centered(&self, s: &str, cx: f32, y: f32, size: f32, color: Color, bold: bool) {
        let w = self.measure(s, size, bold);
        self.text(s, cx - w / 2.0, y, size, color, bold);
    }

    // --------------------------------------------------------------- serpent

    fn draw_serpent(&self, l: &Layout, game: &Game) {
        let snake = game.snake();
        let n = snake.len();
        let c = l.cell;
        // The head slides from the neck into its new cell over the first
        // part of each step; the tail tile shrinks out of the cell it left.
        let slide =
            if self.reduced_motion || !matches!(game.phase(), Phase::Playing | Phase::Paused) {
                1.0
            } else {
                smoothstep(game.step_progress() as f32 * 2.5)
            };

        if let (Some(tail), Some(&last)) = (game.vacated(), snake.back()) {
            if slide < 1.0 && adjacent(tail, last) {
                let k = 1.0 - slide;
                body_tile(l, tail, 0.6 * k, marked(game.stone_id(n)));
            }
        }

        for (i, &p) in snake.iter().enumerate().skip(1).rev() {
            let from_tail = n - 1 - i;
            let size = match from_tail {
                0 => 0.6,
                1 => 0.72,
                2 => 0.84,
                _ => 0.94,
            };
            body_tile(l, p, size, marked(game.stone_id(i)));
        }

        let head = snake[0];
        let at = match snake.get(1) {
            Some(&neck) if adjacent(neck, head) => l.center_of(neck).lerp(l.center_of(head), slide),
            _ => l.center_of(head),
        };
        draw_head(at, game.dir(), c);
    }

    // ---------------------------------------------------------------- strip

    /// The carved strip under the panel: score, best, mode and speed in
    /// columns, then the pickup legend.
    fn draw_strip(&self, l: &Layout, game: &Game) {
        let c = l.cell;
        let ty = l.ty;
        let label_y = l.bottom() + c * 1.25;
        let value_y = label_y + ty.t36 * 1.05;
        let label = shade(CARRARA, 0.82);
        let cols = [
            ("Score", game.score().to_string()),
            ("Best", game.best().to_string()),
            ("Mode", game.difficulty().label().to_owned()),
            ("Speed", roman(game.speed_level())),
        ];
        let flash = self.fx.speed_flash();
        let mut x = l.origin.x;
        for (i, (name, value)) in cols.into_iter().enumerate() {
            // The speed numeral glows ochre for a moment when it goes up.
            let face = if i == 3 && flash > 0.0 {
                mix(CARRARA, OCHRE, flash)
            } else {
                CARRARA
            };
            self.carved(name, x, label_y, ty.t18, label, false);
            self.carved(&value, x, value_y, ty.t36, face, true);
            x += c * 6.5;
        }
        self.draw_legend(l, x + c * 1.0, label_y);
    }

    /// Eight pickups with their points, in two rows of four, right of the
    /// numbers.
    fn draw_legend(&self, l: &Layout, left: f32, top_baseline: f32) {
        let c = l.cell;
        let col = ((l.origin.x + l.board.x - left) / 4.0).max(c * 4.0);
        for (i, kind) in FoodKind::ALL.iter().enumerate() {
            let x = left + col * (i % 4) as f32;
            let y = top_baseline + (i / 4) as f32 * c * 1.45;
            pickups::draw(*kind, vec2(x + c * 0.5, y - c * 0.32), c * 0.9);
            let s = format!("{} {}", kind.name(), kind.points());
            self.carved(&s, x + c * 1.2, y, l.ty.t18, shade(CARRARA, 0.9), false);
        }
    }

    // ----------------------------------------------------------------- menu

    fn draw_menu(&self, l: &Layout, selected: usize, best: u32) {
        draw_panel(l);
        draw_title_tiles(l, 1.0);
        draw_frame_strokes(l, false);

        let c = l.cell;
        let ty = l.ty;
        let cx = l.center().x;
        let mut y = l.origin.y + c * 13.6;
        for (i, d) in Difficulty::ALL.iter().enumerate() {
            let chosen = i == selected;
            let color = if chosen { INK } else { shade(SLATE, 1.25) };
            let w = self.measure(d.label(), ty.t36, chosen);
            self.text(d.label(), cx - w / 2.0, y, ty.t36, color, chosen);
            if chosen {
                draw_head(
                    vec2(cx - w / 2.0 - c * 1.4, y - ty.t36 * 0.33),
                    Dir::Right,
                    c,
                );
            }
            y += c * 2.0;
        }

        let help_y = l.bottom() + c * 1.6;
        let line = format!("Best {best}");
        self.carved(&line, l.origin.x, help_y, ty.t24, CARRARA, true);
        let keys = "Up and down to choose, Enter or Space to start, Q to quit";
        let w = self.measure(keys, ty.t18, false);
        self.carved(
            keys,
            l.origin.x + l.board.x - w,
            help_y,
            ty.t18,
            shade(CARRARA, 0.85),
            false,
        );
    }

    // ------------------------------------------------------ pause, results

    fn draw_paused(&self, l: &Layout) {
        draw_rectangle(
            l.origin.x,
            l.origin.y,
            l.board.x,
            l.board.y,
            with_alpha(GROUT, 0.72),
        );
        let c = l.center();
        self.centered("Paused", c.x, c.y, l.ty.t48, CARRARA, true);
        let help = "P or Esc to carry on, Q to quit";
        self.centered(help, c.x, c.y + l.cell * 1.6, l.ty.t18, CARRARA, false);
    }

    fn draw_results(&self, l: &Layout, game: &Game) {
        draw_rectangle(
            l.origin.x,
            l.origin.y,
            l.board.x,
            l.board.y,
            with_alpha(GROUT, 0.72),
        );
        let c = l.cell;
        let cx = l.center().x;
        let mut y = l.origin.y + c * 6.0;
        let headline = match game.end_cause() {
            Some(EndCause::Complete) => "Floor complete",
            _ => "The floor cracked",
        };
        self.centered(headline, cx, y, l.ty.t48, CARRARA, true);
        y += c * 2.4;
        self.centered(
            &format!("Score {}", game.score()),
            cx,
            y,
            l.ty.t36,
            CARRARA,
            true,
        );
        y += c * 1.8;
        self.centered(
            &format!("Best {}", game.best()),
            cx,
            y,
            l.ty.t24,
            CARRARA,
            false,
        );
        if game.is_new_best() {
            y += c * 1.5;
            self.centered("New best", cx, y, l.ty.t24, OCHRE, true);
        }
        y += c * 2.8;
        self.centered("Press R to play again", cx, y, l.ty.t24, CARRARA, true);
        y += c * 1.3;
        let help = "Enter or Esc for the menu, Q to quit";
        self.centered(help, cx, y, l.ty.t18, CARRARA, false);
    }
}

/// Every other stone carries a diamond.
fn marked(stone_id: u64) -> bool {
    stone_id.is_multiple_of(2)
}

fn adjacent(a: Pos, b: Pos) -> bool {
    (a.x - b.x).abs() + (a.y - b.y).abs() == 1
}

// ------------------------------------------------------------------ stones

/// One stone: a face with a lighter top edge and a darker bottom edge, so
/// it reads as set slightly proud of the grout.
fn tessera(x: f32, y: f32, w: f32, h: f32, face: Color) {
    let edge = (w * 0.07).max(1.0);
    draw_rectangle(x, y, w, h, face);
    draw_rectangle(x, y, w, edge, shade(face, 1.07));
    draw_rectangle(x, y + h - edge, w, edge, shade(face, 0.86));
}

/// The grout bed and every marble and frame stone, each with its own small
/// irregularity in tone, size and placement, as hand-laid stones have.
fn draw_panel(l: &Layout) {
    let c = l.cell;
    draw_rectangle(l.origin.x, l.origin.y, l.board.x, l.board.y, GROUT);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let p = Pos::new(x, y);
            let tone = 1.0 + (cell_noise(x, y, 1) - 0.5) * 0.08;
            let face = shade(if p.is_frame() { BRICK } else { CARRARA }, tone);
            let gap = c * (0.09 + cell_noise(x, y, 2) * 0.05);
            let jx = (cell_noise(x, y, 3) - 0.5) * c * 0.05;
            let jy = (cell_noise(x, y, 4) - 0.5) * c * 0.05;
            let at = l.cell_at(p);
            tessera(
                at.x + gap / 2.0 + jx,
                at.y + gap / 2.0 + jy,
                c - gap,
                c - gap,
                face,
            );
        }
    }
}

/// The meander: a running key in marble along the brick band. It is drawn
/// again over the serpent so the serpent reads as slipping under the frame
/// when it wraps.
fn draw_frame_strokes(l: &Layout, over_serpent: bool) {
    let c = l.cell;
    let thick = (c * 0.12).max(1.5);
    let color = if over_serpent {
        with_alpha(CARRARA, 0.85)
    } else {
        CARRARA
    };
    let seg = |a: Vec2, b: Vec2| draw_line(a.x, a.y, b.x, b.y, thick, color);

    // One key per cell, measured from the band's inner edge: `along` runs
    // clockwise round the frame, `across` points out from the panel.
    let key = |origin: Vec2, along: Vec2, across: Vec2| {
        let at = |u: f32, v: f32| origin + along * (u * c) + across * (v * c);
        seg(at(0.0, 0.78), at(1.0, 0.78));
        seg(at(0.78, 0.78), at(0.78, 0.22));
        seg(at(0.78, 0.22), at(0.22, 0.22));
        seg(at(0.22, 0.22), at(0.22, 0.56));
        seg(at(0.22, 0.56), at(0.52, 0.56));
    };

    let (w, h) = (l.board.x, l.board.y);
    let o = l.origin;
    for x in 1..WIDTH - 1 {
        let fx = x as f32 * c;
        key(o + vec2(fx, c), vec2(1.0, 0.0), vec2(0.0, -1.0));
        key(o + vec2(fx + c, h - c), vec2(-1.0, 0.0), vec2(0.0, 1.0));
    }
    for y in 1..HEIGHT - 1 {
        let fy = y as f32 * c;
        key(o + vec2(w - c, fy), vec2(0.0, 1.0), vec2(1.0, 0.0));
        key(o + vec2(c, fy + c), vec2(0.0, -1.0), vec2(-1.0, 0.0));
    }
    // Corner stones.
    for (x, y) in [
        (0, 0),
        (WIDTH - 1, 0),
        (0, HEIGHT - 1),
        (WIDTH - 1, HEIGHT - 1),
    ] {
        let at = l.cell_at(Pos::new(x, y));
        let s = c * 0.5;
        draw_rectangle(
            at.x + (c - s) / 2.0,
            at.y + (c - s) / 2.0,
            s,
            s,
            with_alpha(OCHRE, color.a),
        );
    }
}

/// A body stone: slate, with an ochre diamond on every other stone. Which
/// stones are marked follows `Game::stone_id`, so the markings stay put on
/// the body as it moves.
fn body_tile(l: &Layout, p: Pos, size: f32, marked: bool) {
    if size <= 0.0 {
        return;
    }
    let c = l.cell;
    let s = c * size;
    let center = l.center_of(p);
    let tone = 1.0 + (cell_noise(p.x, p.y, 7) - 0.5) * 0.06;
    tessera(
        center.x - s / 2.0,
        center.y - s / 2.0,
        s,
        s,
        shade(SLATE, tone),
    );
    if marked {
        let r = s * 0.32;
        let (t, b) = (center - vec2(0.0, r), center + vec2(0.0, r));
        let (lf, rt) = (center - vec2(r, 0.0), center + vec2(r, 0.0));
        draw_triangle(t, lf, rt, OCHRE);
        draw_triangle(b, lf, rt, OCHRE);
    }
}

/// The head piece: a viper's broad, wedge-shaped head pointing along `dir`,
/// with ochre eyes and slit pupils. Drawn with an ink edge so its direction
/// reads on any stone.
pub fn draw_head(center: Vec2, dir: Dir, cell: f32) {
    let (dx, dy) = dir.delta();
    let fwd = vec2(dx as f32, dy as f32);
    let side = vec2(-fwd.y, fwd.x);
    let at = |u: f32, v: f32| center + (fwd * u + side * v) * cell;
    // A spade: narrow at the neck, widest across the jaw, tapering to a
    // blunt snout.
    let outline = [
        (-0.52, -0.26),
        (-0.22, -0.50),
        (0.16, -0.46),
        (0.50, -0.20),
        (0.58, 0.0),
        (0.50, 0.20),
        (0.16, 0.46),
        (-0.22, 0.50),
        (-0.52, 0.26),
    ];
    let fan = |grow: f32, color: Color| {
        let mid = at(-0.04, 0.0);
        let pts: Vec<Vec2> = outline
            .iter()
            .map(|&(u, v)| {
                let p = at(u, v);
                p + (p - mid).normalize_or_zero() * grow
            })
            .collect();
        for i in 0..pts.len() {
            draw_triangle(mid, pts[i], pts[(i + 1) % pts.len()], color);
        }
    };
    fan((cell * 0.07).max(1.0), INK);
    fan(0.0, shade(SLATE, 0.82));
    // The viper's chevron, pointing the way it's going.
    let w = (cell * 0.09).max(1.0);
    for v in [-0.26, 0.26] {
        let (a, b) = (at(-0.34, v), at(0.10, 0.0));
        draw_line(a.x, a.y, b.x, b.y, w, OCHRE);
    }
    for v in [-0.27, 0.27] {
        let eye = at(0.26, v);
        draw_circle(eye.x, eye.y, cell * 0.1, OCHRE);
        draw_circle(eye.x, eye.y, cell * 0.045, INK);
    }
}

/// "VIPER" laid in slate tesserae on the panel, five rows by letter.
/// `laid` (0..1) is how much of it has been set, left to right.
fn draw_title_tiles(l: &Layout, laid: f32) {
    const GLYPHS: [[&str; 7]; 5] = [
        [
            "X...X", "X...X", "X...X", "X...X", ".X.X.", ".X.X.", "..X..",
        ],
        [
            "XXXXX", "..X..", "..X..", "..X..", "..X..", "..X..", "XXXXX",
        ],
        [
            "XXXX.", "X...X", "X...X", "XXXX.", "X....", "X....", "X....",
        ],
        [
            "XXXXX", "X....", "X....", "XXXX.", "X....", "X....", "XXXXX",
        ],
        [
            "XXXX.", "X...X", "X...X", "XXXX.", "X.X..", "X..X.", "X...X",
        ],
    ];
    let left = (WIDTH - 29) / 2;
    let top = 3;
    let total = 29.0;
    for (g, glyph) in GLYPHS.iter().enumerate() {
        for (row, line) in glyph.iter().enumerate() {
            for (col, ch) in line.chars().enumerate() {
                if ch != 'X' {
                    continue;
                }
                let x = left + (g * 6 + col) as i32;
                let y = top + row as i32;
                let order = (g * 6 + col) as f32 / total;
                if order > laid {
                    continue;
                }
                body_tile(l, Pos::new(x, y), 0.94, (x + y).rem_euclid(2) == 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance.
    fn luminance(c: Color) -> f32 {
        let lin = |v: f32| {
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn roman_numerals_for_every_speed_level() {
        let want = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
        for (i, w) in want.iter().enumerate() {
            assert_eq!(roman(i as u32 + 1), *w);
        }
        assert_eq!(roman(42), "XLII");
    }

    #[test]
    fn serpent_frame_and_ink_stand_out_from_marble() {
        for (name, c) in [("slate", SLATE), ("brick", BRICK), ("ink", INK)] {
            let ratio = contrast(c, CARRARA);
            assert!(ratio >= 3.0, "{name} is only {ratio:.2}:1 on marble");
        }
        // Ochre markings sit on slate.
        assert!(contrast(OCHRE, SLATE) >= 3.0);
    }

    #[test]
    fn carved_text_is_readable_on_the_floor() {
        let ratio = contrast(CARRARA, FLOOR);
        assert!(ratio >= 4.5, "marble text on floor is {ratio:.2}:1");
    }

    #[test]
    fn cell_noise_is_stable_and_in_range() {
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let v = cell_noise(x, y, 1);
                assert!((0.0..=1.0).contains(&v));
                assert_eq!(v, cell_noise(x, y, 1));
            }
        }
        assert_ne!(cell_noise(3, 4, 1), cell_noise(4, 3, 1));
    }
}
