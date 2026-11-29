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

use viper::platform;

use crate::fx::Fx;
use crate::input;
use crate::pickups;
use crate::{Screen, MOTION_ITEM};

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

/// Domitian, an OFL cut of Palatino from URW's Palladio, built into the
/// binary so the text looks the same everywhere, Android included. See
/// `assets/fonts/README.md` for its license.
const BOLD_FONT: &[u8] = include_bytes!("../assets/fonts/Domitian-Bold.otf");
const REGULAR_FONT: &[u8] = include_bytes!("../assets/fonts/Domitian-Roman.otf");

/// Bold for the title, numbers and headlines; regular for labels and help.
/// A font that fails to load falls back to macroquad's built-in one.
pub struct Fonts {
    bold: Option<Font>,
    regular: Option<Font>,
}

impl Fonts {
    pub fn load() -> Self {
        Self {
            bold: load_ttf_font_from_bytes(BOLD_FONT).ok(),
            regular: load_ttf_font_from_bytes(REGULAR_FONT).ok(),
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

/// The carved strip under a turned board, in cells: the stats row, then
/// the pickup legend on its own row.
const TURNED_STRIP: f32 = 7.6;

/// Whether to draw the board a quarter turn anticlockwise, standing 22
/// wide and 50 tall: on a touch screen held upright. The game is the same;
/// only the view turns, and swipes are turned back to match.
pub fn board_turned() -> bool {
    platform::is_touch_device() && screen_height() > screen_width()
}

/// Where game cell (x, y) sits on the turned board, in screen cells. Game
/// right is screen up, so the serpent starts low and heads up the phone.
fn turn_cell(x: i32, y: i32) -> (i32, i32) {
    (y, WIDTH - 1 - x)
}

/// A point in game cell units on the turned board, in screen cell units.
fn turn_point(v: Vec2) -> Vec2 {
    vec2(v.y, WIDTH as f32 - v.x)
}

/// A game direction as it looks on the turned board.
pub fn turn_dir(d: Dir) -> Dir {
    match d {
        Dir::Right => Dir::Up,
        Dir::Up => Dir::Left,
        Dir::Left => Dir::Down,
        Dir::Down => Dir::Right,
    }
}

/// A direction seen on the turned board, as the game's direction.
pub fn unturn_dir(d: Dir) -> Dir {
    match d {
        Dir::Up => Dir::Right,
        Dir::Left => Dir::Up,
        Dir::Down => Dir::Left,
        Dir::Right => Dir::Down,
    }
}

pub struct Layout {
    pub cell: f32,
    pub origin: Vec2,
    /// The board's size on screen, in pixels.
    pub board: Vec2,
    /// Drawn a quarter turn for portrait; see `board_turned`.
    turned: bool,
    ty: Type,
}

impl Layout {
    pub fn compute(offset: Vec2) -> Self {
        let (sw, sh) = (screen_width(), screen_height());
        let turned = board_turned();
        let (cell, board, origin) = if turned {
            // The pause button keeps the top of the screen; the board and
            // its strip share the rest.
            let top = input::pause_band();
            let cell = (sw / (HEIGHT as f32 + 2.0))
                .min((sh - top) / (WIDTH as f32 + TURNED_STRIP + 0.5))
                .floor()
                .max(8.0);
            let board = vec2(cell * HEIGHT as f32, cell * WIDTH as f32);
            let strip = cell * TURNED_STRIP;
            let origin = vec2(
                ((sw - board.x) / 2.0).floor(),
                (top + ((sh - top - board.y - strip) / 2.0).max(0.0)).floor(),
            );
            (cell, board, origin)
        } else {
            let cell = (sw / 54.0).min(sh * 0.74 / HEIGHT as f32).floor().max(8.0);
            let board = vec2(cell * WIDTH as f32, cell * HEIGHT as f32);
            let strip = cell * 4.6;
            let origin = vec2(
                ((sw - board.x) / 2.0).floor(),
                ((sh - board.y - strip) / 2.0).max(cell * 0.5).floor(),
            );
            (cell, board, origin)
        };
        let origin = origin + offset;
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
            turned,
            ty,
        }
    }

    /// The board's size in screen cells, across and down.
    fn grid(&self) -> (i32, i32) {
        if self.turned {
            (HEIGHT, WIDTH)
        } else {
            (WIDTH, HEIGHT)
        }
    }

    /// The top-left corner of a screen cell.
    fn grid_at(&self, sx: i32, sy: i32) -> Vec2 {
        self.origin + vec2(sx as f32, sy as f32) * self.cell
    }

    /// The top-left corner of game cell `p` on screen.
    pub fn cell_at(&self, p: Pos) -> Vec2 {
        let (sx, sy) = if self.turned {
            turn_cell(p.x, p.y)
        } else {
            (p.x, p.y)
        };
        self.grid_at(sx, sy)
    }

    /// A point in game cell units, as the effects keep them, in pixels.
    pub fn to_px(&self, v: Vec2) -> Vec2 {
        let v = if self.turned { turn_point(v) } else { v };
        self.origin + v * self.cell
    }

    /// A game direction as it is drawn.
    fn screen_dir(&self, d: Dir) -> Dir {
        if self.turned {
            turn_dir(d)
        } else {
            d
        }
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
    /// Touch help instead of key help.
    touch: bool,
    /// Seconds spent on the menu, for the title ripple (played once).
    title_clock: f32,
    /// Seconds since the results slab appeared.
    results_clock: f32,
}

/// Seconds for the title's tiles to be laid, left to right.
const TITLE_RIPPLE: f32 = 0.9;
/// How long a single title tile takes to settle.
const TILE_SETTLE: f32 = 0.16;
/// Seconds for the menu choices to fade in once the title is laid.
const MENU_FADE: f32 = 0.35;
const SLAB_RISE: f32 = 0.4;

impl Renderer {
    pub fn new(fonts: Fonts, reduced_motion: bool, touch: bool) -> Self {
        Self {
            fonts,
            fx: Fx::new(reduced_motion),
            reduced_motion,
            touch,
            title_clock: 0.0,
            results_clock: 0.0,
        }
    }

    pub fn set_reduced_motion(&mut self, on: bool) {
        self.reduced_motion = on;
        self.fx.set_reduced_motion(on);
    }

    pub fn handle(&mut self, events: &[Event]) {
        for event in events {
            self.fx.handle(event);
        }
    }

    /// Draw a frame. `pause_button` is where the touch pause button goes;
    /// it shows only while playing or paused.
    pub fn draw(
        &mut self,
        screen: &Screen,
        best: u32,
        muted: bool,
        pause_button: Option<Rect>,
        dt: f64,
    ) {
        clear_background(FLOOR);
        self.fx.update(dt as f32);
        let still = Layout::compute(Vec2::ZERO);
        match screen {
            Screen::Menu { selected } => {
                self.fx.clear();
                self.title_clock += dt as f32;
                self.draw_menu(&still, *selected, best);
            }
            Screen::Play(game) => {
                let l = Layout::compute(self.fx.shake(still.cell));
                draw_panel(&l);
                for food in game.foods() {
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
                    Phase::Over => {
                        self.results_clock += dt as f32;
                        self.draw_results(&still, game);
                    }
                    _ => self.results_clock = 0.0,
                }
                let paused = game.phase() == Phase::Paused;
                if let (Some(r), Phase::Playing | Phase::Paused) = (pause_button, game.phase()) {
                    draw_pause_button(r, paused);
                }
            }
        }
        if muted {
            let note = "Sound off, M to turn on";
            let w = self.measure(note, still.ty.t18, false);
            let x = still.origin.x + still.board.x - w;
            let y = still.bottom() + still.cell * 4.0;
            self.carved(note, x, y, still.ty.t18, shade(CARRARA, 0.85), false);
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
        let lip_color = with_alpha(shade(FLOOR, 0.55), color.a);
        self.text(s, x, y - lip, size, lip_color, bold);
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
        let slide = if self.reduced_motion
            || !game.has_moved()
            || !matches!(game.phase(), Phase::Playing | Phase::Paused)
        {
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
        draw_head(at, l.screen_dir(game.dir()), c);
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
        // Column starts in cells. Turned, they close up, leaving the mode
        // the room "Normal" needs, and the legend gets its own row.
        let (starts, legend_label_y) = if l.turned {
            ([0.0, 4.5, 9.5, 16.0], value_y + c * 1.9)
        } else {
            ([0.0, 6.5, 13.0, 19.5], label_y)
        };
        let flash = self.fx.speed_flash();
        for (i, (name, value)) in cols.into_iter().enumerate() {
            // The speed numeral glows ochre for a moment when it goes up.
            let face = if i == 3 && flash > 0.0 {
                mix(CARRARA, OCHRE, flash)
            } else {
                CARRARA
            };
            let x = l.origin.x + starts[i] * c;
            self.carved(name, x, label_y, ty.t18, label, false);
            self.carved(&value, x, value_y, ty.t36, face, true);
        }
        let legend_value_y = legend_label_y + (value_y - label_y);
        self.draw_legend(l, legend_label_y, legend_value_y);
    }

    /// The eight pickups and their points, in one row ending at the
    /// panel's right edge. The drawings name the pickups; the points are what
    /// the player needs to compare.
    fn draw_legend(&self, l: &Layout, label_y: f32, value_y: f32) {
        let c = l.cell;
        let ty = l.ty;
        let col = c * 2.75;
        let left = l.origin.x + l.board.x - col * FoodKind::ALL.len() as f32 + c * 0.25;
        self.carved("Points", left, label_y, ty.t18, shade(CARRARA, 0.82), false);
        for (i, kind) in FoodKind::ALL.iter().enumerate() {
            let x = left + col * i as f32;
            let y = value_y - ty.t36 * 0.12;
            pickups::draw(*kind, vec2(x + c * 0.5, y - c * 0.36), c * 0.95);
            let points = kind.points().to_string();
            self.carved(&points, x + c * 1.1, y, ty.t24, CARRARA, true);
        }
    }

    // ----------------------------------------------------------------- menu

    /// The menu, and the one choreographed moment: VIPER is laid tile by
    /// tile on the empty floor, then the choices fade in beneath it.
    fn draw_menu(&self, l: &Layout, selected: usize, best: u32) {
        let t = if self.reduced_motion {
            f32::INFINITY
        } else {
            self.title_clock
        };
        draw_panel(l);
        draw_title_tiles(l, t);
        draw_frame_strokes(l, false);

        let a = smoothstep((t - TITLE_RIPPLE - TILE_SETTLE) / MENU_FADE);
        if a <= 0.0 {
            return;
        }
        let c = l.cell;
        let ty = l.ty;
        let cx = l.center().x;
        // Under the title: one line across, or two on a turned board.
        let mut y = l.origin.y + c * if l.turned { 25.6 } else { 13.6 };
        for (i, d) in Difficulty::ALL.iter().enumerate() {
            let chosen = i == selected;
            let color = if chosen { INK } else { shade(SLATE, 1.25) };
            let w = self.measure(d.label(), ty.t36, chosen);
            self.text(
                d.label(),
                cx - w / 2.0,
                y,
                ty.t36,
                with_alpha(color, a),
                chosen,
            );
            if chosen && a > 0.5 {
                draw_head(
                    vec2(cx - w / 2.0 - c * 1.4, y - ty.t36 * 0.33),
                    Dir::Right,
                    c,
                );
            }
            y += c * 2.0;
        }

        // The one setting, smaller, under the modes.
        let chosen = selected == MOTION_ITEM;
        let color = if chosen { INK } else { shade(SLATE, 1.25) };
        let label = if self.reduced_motion {
            "Reduced motion: on"
        } else {
            "Reduced motion: off"
        };
        let w = self.measure(label, ty.t24, chosen);
        self.text(label, cx - w / 2.0, y, ty.t24, with_alpha(color, a), chosen);
        if chosen && a > 0.5 {
            draw_head(
                vec2(cx - w / 2.0 - c * 1.4, y - ty.t24 * 0.33),
                Dir::Right,
                c,
            );
        }

        let help_y = l.bottom() + c * 1.6;
        let line = format!("Best {best}");
        self.carved(
            &line,
            l.origin.x,
            help_y,
            ty.t24,
            with_alpha(CARRARA, a),
            true,
        );
        let keys = if self.touch {
            "Swipe up or down to choose, tap to start"
        } else {
            "Up and down to choose, Enter or Space to start, Q to quit"
        };
        let w = self.measure(keys, ty.t18, false);
        self.carved(
            keys,
            l.origin.x + l.board.x - w,
            help_y,
            ty.t18,
            with_alpha(shade(CARRARA, 0.85), a),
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
        let help = if self.touch {
            "Tap to carry on"
        } else {
            "P or Esc to carry on, Q to quit"
        };
        self.centered(help, c.x, c.y + l.cell * 1.6, l.ty.t18, CARRARA, false);
    }

    /// The results, carved on a tabula ansata: a stone plaque with
    /// dovetail handles, rising onto the dimmed floor.
    fn draw_results(&self, l: &Layout, game: &Game) {
        let c = l.cell;
        let ty = l.ty;
        let a = if self.reduced_motion {
            1.0
        } else {
            smoothstep(self.results_clock / SLAB_RISE)
        };
        let rise = (1.0 - a) * (1.0 - a) * c * 2.0;
        draw_rectangle(
            l.origin.x,
            l.origin.y,
            l.board.x,
            l.board.y,
            with_alpha(GROUT, 0.72 * a),
        );

        let size = plaque_size(l, self.touch);
        let top_left = l.center() - size / 2.0 + vec2(0.0, rise);
        draw_tabula(top_left, size, c, a);

        let ink = with_alpha(INK, a);
        let faint = with_alpha(shade(SLATE, 1.4), a);
        let gilt = with_alpha(shade(OCHRE, 0.85), a);
        let cx = top_left.x + size.x / 2.0;
        let mut y = top_left.y + c * 2.6;
        let headline = match game.end_cause() {
            Some(EndCause::Complete) => "Floor complete",
            _ => "The floor cracked",
        };
        self.centered(headline, cx, y, ty.t36, ink, true);
        y += c * 1.4;

        let stats = game.stats();
        let best_find = stats.best_find();
        let rows: [(&str, String); 7] = [
            ("Score", game.score().to_string()),
            ("Best", game.best().to_string()),
            ("Length", game.snake().len().to_string()),
            ("Finds", stats.total_eaten().to_string()),
            (
                "Best find",
                best_find.map_or("None".to_owned(), |k| k.name().to_owned()),
            ),
            ("Time", format_time(stats.time)),
            ("Mode", game.difficulty().label().to_owned()),
        ];
        let left = top_left.x + c * 3.0;
        let right = top_left.x + size.x - c * 3.0;
        let line_w = (c * 0.05).max(1.0);
        for (label, value) in rows {
            y += c * 1.25;
            let new_best = label == "Best" && game.is_new_best();
            self.text(label, left, y, ty.t24, ink, false);
            let face = if new_best { gilt } else { ink };
            let w = self.measure(&value, ty.t24, true);
            self.text(&value, right - w, y, ty.t24, face, true);
            if let (true, Some(kind)) = (label == "Best find", best_find) {
                pickups::draw(kind, vec2(right - w - c * 0.8, y - ty.t24 * 0.33), c * 0.85);
            }
            if new_best {
                // Gilded, as the letters of a dedication were.
                let note = "New best";
                let nw = self.measure(note, ty.t18, true);
                self.text(note, right - w - c * 0.6 - nw, y, ty.t18, gilt, true);
            }
            // An incised guide line, as on a laid-out inscription.
            let gy = y + c * 0.3;
            draw_line(left, gy, right, gy, line_w, faint);
        }

        if self.touch {
            let [again, menu] = results_buttons_in(l, top_left);
            let faces = [
                (again, SLATE, CARRARA, "Play again"),
                (menu, CARRARA, INK, "Menu"),
            ];
            for (r, face, label, text) in faces {
                let edge = (c * 0.08).max(1.0);
                draw_rectangle(
                    r.x - edge,
                    r.y - edge,
                    r.w + edge * 2.0,
                    r.h + edge * 2.0,
                    ink,
                );
                tessera(r.x, r.y, r.w, r.h, with_alpha(face, a));
                let baseline = r.y + r.h / 2.0 + ty.t24 * 0.33;
                self.centered(
                    text,
                    r.center().x,
                    baseline,
                    ty.t24,
                    with_alpha(label, a),
                    true,
                );
            }
            return;
        }
        y += c * 2.0;
        self.centered("Press R to play again", cx, y, ty.t24, ink, true);
        y += c * 1.1;
        let help = "Enter or Esc for the menu, Q to quit";
        self.centered(help, cx, y, ty.t18, with_alpha(SLATE, a), false);
    }
}

/// The results plaque's size: narrower on a turned board, and taller on a
/// touch screen to hold its two buttons.
fn plaque_size(l: &Layout, touch: bool) -> Vec2 {
    let c = l.cell;
    vec2(
        c * if l.turned { 20.0 } else { 22.0 },
        c * if touch { 19.4 } else { 17.6 },
    )
}

/// The touch buttons along the foot of a plaque at `top_left`: play again,
/// then menu. They are about 2.6 cells tall, over 40 dp on a phone.
fn results_buttons_in(l: &Layout, top_left: Vec2) -> [Rect; 2] {
    let c = l.cell;
    let size = plaque_size(l, true);
    let (h, gap) = (c * 2.6, c * 0.8);
    let w = (size.x - c * 6.0 - gap) / 2.0;
    let x = top_left.x + c * 3.0;
    let y = top_left.y + size.y - c * 1.4 - h;
    [Rect::new(x, y, w, h), Rect::new(x + w + gap, y, w, h)]
}

/// Where the results buttons are once the plaque has landed, for hit
/// testing taps: play again, then menu.
pub fn results_buttons() -> [Rect; 2] {
    let l = Layout::compute(Vec2::ZERO);
    let top_left = l.center() - plaque_size(&l, true) / 2.0;
    results_buttons_in(&l, top_left)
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
    let (cols, rows) = l.grid();
    let o = l.origin;
    for x in 1..cols - 1 {
        let fx = x as f32 * c;
        key(o + vec2(fx, c), vec2(1.0, 0.0), vec2(0.0, -1.0));
        key(o + vec2(fx + c, h - c), vec2(-1.0, 0.0), vec2(0.0, 1.0));
    }
    for y in 1..rows - 1 {
        let fy = y as f32 * c;
        key(o + vec2(w - c, fy), vec2(0.0, 1.0), vec2(1.0, 0.0));
        key(o + vec2(c, fy + c), vec2(0.0, -1.0), vec2(-1.0, 0.0));
    }
    // Corner stones.
    for (x, y) in [(0, 0), (cols - 1, 0), (0, rows - 1), (cols - 1, rows - 1)] {
        let at = l.grid_at(x, y);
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
    slate_stone(l.center_of(p), l.cell * size, (p.x, p.y), marked);
}

/// A slate stone of side `s` at `center`. `seed` varies its tone.
fn slate_stone(center: Vec2, s: f32, seed: (i32, i32), marked: bool) {
    if s <= 0.0 {
        return;
    }
    let tone = 1.0 + (cell_noise(seed.0, seed.1, 7) - 0.5) * 0.06;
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

/// The touch pause button: a marble stone with an ink edge, carrying two
/// slate bars, or a slate arrow to carry on while paused.
fn draw_pause_button(r: Rect, paused: bool) {
    let edge = (r.w * 0.04).max(1.0);
    draw_rectangle(
        r.x - edge,
        r.y - edge,
        r.w + edge * 2.0,
        r.h + edge * 2.0,
        INK,
    );
    tessera(r.x, r.y, r.w, r.h, CARRARA);
    let c = r.center();
    let s = r.w * 0.22;
    if paused {
        draw_triangle(
            c + vec2(-s * 0.8, -s),
            c + vec2(-s * 0.8, s),
            c + vec2(s, 0.0),
            SLATE,
        );
    } else {
        for dx in [-0.6, 0.25] {
            draw_rectangle(c.x + dx * s, c.y - s, s * 0.35, s * 2.0, SLATE);
        }
    }
}

/// "VIPER" laid in slate tesserae on the panel, 5×7 stones a letter.
/// `t` is seconds since the menu opened: tiles are set in a ripple from
/// left to right, each pressing in slightly proud and then settling. On a
/// turned board it breaks over two lines, VIP and ER, as Roman inscriptions
/// broke words wherever the line ran out.
fn draw_title_tiles(l: &Layout, t: f32) {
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
    // (first glyph, glyph count, top row) for each line.
    let lines: &[(usize, usize, i32)] = if l.turned {
        &[(0, 3, 3), (3, 2, 11)]
    } else {
        &[(0, 5, 3)]
    };
    let (cols, _) = l.grid();
    let c = l.cell;
    for &(first, count, top) in lines {
        let left = (cols - (count * 6 - 1) as i32) / 2;
        for (g, glyph) in GLYPHS.iter().enumerate().skip(first).take(count) {
            for (row, line) in glyph.iter().enumerate() {
                for (col, ch) in line.chars().enumerate() {
                    if ch != 'X' {
                        continue;
                    }
                    let x = left + ((g - first) * 6 + col) as i32;
                    let y = top + row as i32;
                    let order = (g * 6 + col) as f32 / 28.0 * 0.92 + row as f32 * 0.012;
                    let age = t - order * TITLE_RIPPLE;
                    if age < 0.0 {
                        continue;
                    }
                    let settle = 1.0 - smoothstep(age / TILE_SETTLE);
                    let size = 0.94 + 0.34 * settle;
                    let center = l.grid_at(x, y) + Vec2::splat(c / 2.0);
                    slate_stone(center, c * size, (x, y), (x + y).rem_euclid(2) == 0);
                }
            }
        }
    }
}

/// The plaque: a marble slab with an incised double border and a
/// dovetail handle (ansa) on each side, each with a fixing hole.
fn draw_tabula(top_left: Vec2, size: Vec2, c: f32, a: f32) {
    let slab = with_alpha(hex(0xE6E7E2), a);
    let edge = with_alpha(INK, a);
    let cy = top_left.y + size.y / 2.0;
    let (left, right) = (top_left.x, top_left.x + size.x);
    let ear = c * 2.4;
    let half = size.y * 0.32;
    // A soft drop shadow so the slab sits on the floor.
    let drop = c * 0.25;
    draw_rectangle(
        left + drop,
        top_left.y + drop,
        size.x,
        size.y,
        with_alpha(INK, 0.35 * a),
    );
    for (base_x, dir) in [(left, -1.0), (right, 1.0)] {
        let tip = vec2(base_x, cy);
        let b1 = vec2(base_x + dir * ear, cy - half);
        let b2 = vec2(base_x + dir * ear, cy + half);
        let grow = c * 0.12;
        let g1 = b1 + vec2(dir * grow, -grow);
        let g2 = b2 + vec2(dir * grow, grow);
        draw_triangle(tip - vec2(dir * grow, 0.0), g1, g2, edge);
        draw_triangle(tip, b1, b2, slab);
        let hole = vec2(base_x + dir * ear * 0.62, cy);
        draw_circle(hole.x, hole.y, c * 0.16, edge);
    }
    let border = c * 0.12;
    draw_rectangle(
        left - border,
        top_left.y - border,
        size.x + border * 2.0,
        size.y + border * 2.0,
        edge,
    );
    draw_rectangle(left, top_left.y, size.x, size.y, slab);
    let line = (c * 0.06).max(1.0);
    for inset in [c * 0.6, c * 0.85] {
        draw_rectangle_lines(
            left + inset,
            top_left.y + inset,
            size.x - inset * 2.0,
            size.y - inset * 2.0,
            line,
            with_alpha(shade(SLATE, 1.5), a),
        );
    }
}

/// Play time as m:ss.
pub fn format_time(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    format!("{}:{:02}", total / 60, total % 60)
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
    fn turning_a_direction_and_back_is_a_no_op() {
        for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
            assert_eq!(unturn_dir(turn_dir(d)), d);
            assert_eq!(turn_dir(unturn_dir(d)), d);
        }
    }

    #[test]
    fn a_turned_move_goes_the_way_its_turned_direction_points() {
        for (x, y) in [(5, 5), (0, 0), (WIDTH - 2, HEIGHT - 2), (20, 11)] {
            for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
                let (dx, dy) = d.delta();
                let (nx, ny) = (x + dx, y + dy);
                if !(0..WIDTH).contains(&nx) || !(0..HEIGHT).contains(&ny) {
                    continue;
                }
                let (sx, sy) = turn_cell(x, y);
                let (tx, ty) = turn_dir(d).delta();
                assert_eq!(
                    turn_cell(nx, ny),
                    (sx + tx, sy + ty),
                    "{d:?} from ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn the_turned_board_stands_22_wide_and_50_tall() {
        let mut seen = std::collections::HashSet::new();
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let (sx, sy) = turn_cell(x, y);
                assert!((0..HEIGHT).contains(&sx) && (0..WIDTH).contains(&sy));
                assert!(seen.insert((sx, sy)));
                // A cell's centre lands in the middle of its turned cell.
                let c = turn_point(vec2(x as f32 + 0.5, y as f32 + 0.5));
                assert_eq!(c, vec2(sx as f32 + 0.5, sy as f32 + 0.5));
            }
        }
    }

    #[test]
    fn turned_the_serpent_starts_low_and_heads_up() {
        use viper::core::game::{START, START_DIR};
        let (_, sy) = turn_cell(START[0].x, START[0].y);
        assert!(sy > WIDTH / 2);
        assert_eq!(turn_dir(START_DIR), Dir::Up);
    }

    #[test]
    fn time_reads_as_minutes_and_seconds() {
        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(59.9), "0:59");
        assert_eq!(format_time(83.2), "1:23");
        assert_eq!(format_time(3600.0), "60:00");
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
