//! All drawing. The layout is recomputed from the window size every frame,
//! so resizing just works.
//!
//! This is the plain first pass: flat tiles and the built-in font. The
//! mosaic theme replaces it.

use macroquad::prelude::*;
use viper::core::food::FoodKind;
use viper::core::game::{Difficulty, EndCause, Event, Game, Phase};
use viper::core::grid::{Pos, HEIGHT, WIDTH};

use crate::Screen;

const BACKGROUND: Color = Color::new(0.16, 0.17, 0.18, 1.0);
const FLOOR: Color = Color::new(0.84, 0.85, 0.83, 1.0);
const FRAME: Color = Color::new(0.55, 0.30, 0.24, 1.0);
const HEAD: Color = Color::new(0.20, 0.26, 0.30, 1.0);
const BODY: Color = Color::new(0.30, 0.37, 0.41, 1.0);
const TEXT: Color = Color::new(0.93, 0.93, 0.91, 1.0);
const DIM: Color = Color::new(0.65, 0.66, 0.64, 1.0);
const SHADE: Color = Color::new(0.0, 0.0, 0.0, 0.55);

fn food_color(kind: FoodKind) -> Color {
    let hex = match kind {
        FoodKind::Egg => 0xE9E4D4,
        FoodKind::Fig => 0x7B4A8C,
        FoodKind::Grapes => 0x6E9A3A,
        FoodKind::Pomegranate => 0xB8322A,
        FoodKind::Fish => 0x3F74A8,
        FoodKind::Amphora => 0xB0603A,
        FoodKind::Aureus => 0xD9A520,
        FoodKind::Laurel => 0x2F6B3A,
    };
    Color::from_hex(hex)
}

struct Layout {
    cell: f32,
    origin: Vec2,
    board: Vec2,
}

impl Layout {
    fn compute() -> Self {
        let (sw, sh) = (screen_width(), screen_height());
        let cell = (sw / 54.0).min(sh * 0.74 / HEIGHT as f32).floor().max(8.0);
        let board = vec2(cell * WIDTH as f32, cell * HEIGHT as f32);
        let hud = cell * 5.0;
        let origin = vec2(
            ((sw - board.x) / 2.0).floor(),
            ((sh - board.y - hud) / 2.0).max(cell).floor(),
        );
        Self {
            cell,
            origin,
            board,
        }
    }

    fn cell_at(&self, p: Pos) -> Vec2 {
        self.origin + vec2(p.x as f32, p.y as f32) * self.cell
    }

    fn below_board(&self) -> f32 {
        self.origin.y + self.board.y
    }
}

pub struct Renderer;

impl Renderer {
    pub fn new() -> Self {
        Self
    }

    /// Effects hook. The plain pass has none.
    pub fn handle(&mut self, _events: &[Event]) {}

    pub fn draw(&mut self, screen: &Screen, best: u32, _dt: f64) {
        clear_background(BACKGROUND);
        let l = Layout::compute();
        match screen {
            Screen::Menu { selected } => draw_menu(&l, *selected, best),
            Screen::Play(game) => {
                draw_board(&l, game);
                draw_hud(&l, game);
                match game.phase() {
                    Phase::Paused => draw_paused(&l),
                    Phase::Over => draw_results(&l, game),
                    _ => {}
                }
            }
        }
    }
}

fn text_centered(text: &str, cx: f32, y: f32, size: f32, color: Color) {
    let dims = measure_text(text, None, size as u16, 1.0);
    draw_text(text, (cx - dims.width / 2.0).floor(), y, size, color);
}

fn draw_menu(l: &Layout, selected: usize, best: u32) {
    let cx = screen_width() / 2.0;
    let c = l.cell;
    let mut y = screen_height() * 0.28;
    text_centered("Viper", cx, y, c * 4.0, TEXT);
    y += c * 2.0;
    text_centered(
        "A serpent across a wrapped mosaic floor",
        cx,
        y,
        c * 1.1,
        DIM,
    );
    y += c * 3.0;
    for (i, d) in Difficulty::ALL.iter().enumerate() {
        let (label, color) = if i == selected {
            (format!("> {} <", d.label()), TEXT)
        } else {
            (d.label().to_owned(), DIM)
        };
        text_centered(&label, cx, y, c * 1.5, color);
        y += c * 2.0;
    }
    y += c;
    text_centered(
        "Up and down choose, Enter or Space starts, Q quits",
        cx,
        y,
        c,
        DIM,
    );
    y += c * 2.0;
    text_centered(&format!("Best {best}"), cx, y, c * 1.2, TEXT);
}

fn draw_board(l: &Layout, game: &Game) {
    let c = l.cell;
    let gap = (c * 0.08).max(1.0);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let p = Pos::new(x, y);
            let at = l.cell_at(p);
            let color = if p.is_frame() { FRAME } else { FLOOR };
            draw_rectangle(at.x + gap / 2.0, at.y + gap / 2.0, c - gap, c - gap, color);
        }
    }
    if let Some(food) = game.food() {
        let at = l.cell_at(food.pos) + vec2(c, c) / 2.0;
        draw_circle(at.x, at.y, c * 0.42, food_color(food.kind));
    }
    for (i, &p) in game.snake().iter().enumerate().rev() {
        let at = l.cell_at(p);
        let color = if i == 0 { HEAD } else { BODY };
        draw_rectangle(at.x + gap / 2.0, at.y + gap / 2.0, c - gap, c - gap, color);
    }
}

fn draw_hud(l: &Layout, game: &Game) {
    let c = l.cell;
    let y = l.below_board() + c * 1.6;
    let size = c * 1.0;
    let cols = [
        format!("Score {}", game.score()),
        format!("Best {}", game.best()),
        format!("Mode {}", game.difficulty().label()),
        format!("Speed {}/10", game.speed_level()),
    ];
    for (i, text) in cols.iter().enumerate() {
        draw_text(text, l.origin.x + c * 12.0 * i as f32, y, size, TEXT);
    }
    let mut x = l.origin.x;
    let y = y + c * 1.6;
    for kind in FoodKind::ALL {
        draw_circle(x + c * 0.4, y - c * 0.3, c * 0.35, food_color(kind));
        let label = format!("{} {}", kind.name(), kind.points());
        draw_text(&label, x + c, y, c * 0.8, DIM);
        x += c * 6.2;
    }
}

fn draw_shade(l: &Layout) {
    draw_rectangle(l.origin.x, l.origin.y, l.board.x, l.board.y, SHADE);
}

fn draw_paused(l: &Layout) {
    draw_shade(l);
    let cx = l.origin.x + l.board.x / 2.0;
    let cy = l.origin.y + l.board.y / 2.0;
    text_centered("Paused", cx, cy, l.cell * 2.4, TEXT);
    text_centered(
        "P or Esc to carry on, Q to quit",
        cx,
        cy + l.cell * 2.0,
        l.cell,
        TEXT,
    );
}

fn draw_results(l: &Layout, game: &Game) {
    draw_shade(l);
    let c = l.cell;
    let cx = l.origin.x + l.board.x / 2.0;
    let mut y = l.origin.y + c * 5.0;
    let headline = match game.end_cause() {
        Some(EndCause::Complete) => "Floor complete",
        _ => "The floor cracked",
    };
    text_centered(headline, cx, y, c * 2.4, TEXT);
    y += c * 2.5;
    text_centered(&format!("Score {}", game.score()), cx, y, c * 1.4, TEXT);
    y += c * 1.8;
    text_centered(&format!("Best {}", game.best()), cx, y, c * 1.2, TEXT);
    if game.is_new_best() {
        y += c * 1.6;
        text_centered("New best", cx, y, c * 1.2, food_color(FoodKind::Aureus));
    }
    y += c * 3.0;
    text_centered("Press R to play again", cx, y, c * 1.1, TEXT);
    y += c * 1.5;
    text_centered("Enter or Esc for the menu, Q to quit", cx, y, c, DIM);
}
