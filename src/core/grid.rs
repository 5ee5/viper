//! The board: positions, directions and wrapping.

/// Board size in cells, including the outer frame band (C++ `kBoardWidth`/`kBoardHeight`).
pub const WIDTH: i32 = 50;
pub const HEIGHT: i32 = 22;

/// A cell on the board. `(0, 0)` is the top-left corner and +y points down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

impl Pos {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// The outer ring of cells. The snake may cross it (that's how it wraps),
    /// but food never spawns on it.
    pub fn is_frame(self) -> bool {
        self.x == 0 || self.y == 0 || self.x == WIDTH - 1 || self.y == HEIGHT - 1
    }

    /// One cell in `dir`, wrapped onto the board. The second value is true
    /// when the step went off one edge and came back on the opposite one.
    pub fn step(self, dir: Dir) -> (Pos, bool) {
        let (dx, dy) = dir.delta();
        let raw = Pos::new(self.x + dx, self.y + dy);
        let wrapped = wrap(raw);
        (wrapped, wrapped != raw)
    }
}

/// Wrap each axis on its own, as the C++ `Snake::nextHead()` does.
pub fn wrap(p: Pos) -> Pos {
    Pos::new(p.x.rem_euclid(WIDTH), p.y.rem_euclid(HEIGHT))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    pub fn opposite(self) -> Dir {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }

    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_takes_each_axis_to_the_far_edge() {
        assert_eq!(wrap(Pos::new(-1, 5)), Pos::new(WIDTH - 1, 5));
        assert_eq!(wrap(Pos::new(WIDTH, 5)), Pos::new(0, 5));
        assert_eq!(wrap(Pos::new(7, -1)), Pos::new(7, HEIGHT - 1));
        assert_eq!(wrap(Pos::new(7, HEIGHT)), Pos::new(7, 0));
        assert_eq!(wrap(Pos::new(7, 8)), Pos::new(7, 8));
    }

    #[test]
    fn step_reports_when_it_wrapped() {
        assert_eq!(Pos::new(48, 3).step(Dir::Right), (Pos::new(49, 3), false));
        assert_eq!(Pos::new(49, 3).step(Dir::Right), (Pos::new(0, 3), true));
        assert_eq!(
            Pos::new(3, 0).step(Dir::Up),
            (Pos::new(3, HEIGHT - 1), true)
        );
    }

    #[test]
    fn frame_is_the_outer_ring_only() {
        assert!(Pos::new(0, 10).is_frame());
        assert!(Pos::new(WIDTH - 1, 10).is_frame());
        assert!(Pos::new(10, 0).is_frame());
        assert!(Pos::new(10, HEIGHT - 1).is_frame());
        assert!(!Pos::new(1, 1).is_frame());
        assert!(!Pos::new(WIDTH - 2, HEIGHT - 2).is_frame());
    }

    #[test]
    fn opposites_pair_up() {
        for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
            assert_eq!(d.opposite().opposite(), d);
            let (dx, dy) = d.delta();
            assert_eq!(d.opposite().delta(), (-dx, -dy));
        }
    }
}
