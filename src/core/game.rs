//! Game state and rules: stepping, turning, eating, speed and death.

use std::collections::VecDeque;

use super::food::{self, Food, FoodKind};
use super::grid::{Dir, Pos};
use super::rng::Rng;

/// Fastest step interval, whatever the score (C++ `kMinFrameDelayMs`).
pub const MIN_DELAY_MS: u32 = 55;
/// Every this many points the step gets [`SPEED_STEP_MS`] shorter.
pub const SPEED_EVERY_POINTS: u32 = 8;
pub const SPEED_STEP_MS: u32 = 4;

/// The snake at the start of every run, head first (C++ `Snake::reset()`).
pub const START: [Pos; 3] = [Pos::new(8, 10), Pos::new(7, 10), Pos::new(6, 10)];
pub const START_DIR: Dir = Dir::Right;

/// How many pickups lie on the floor at once. The C++ game had one; on a
/// 48×20 interior that left long stretches of empty travel.
pub const PICKUPS: usize = 5;

/// Turns pressed faster than the snake steps wait here, at most this many.
pub const TURN_QUEUE: usize = 2;
/// A long frame never runs more steps than this; the rest of the backlog is dropped.
pub const MAX_STEPS_PER_UPDATE: u32 = 3;
/// Seconds the death frame holds before the results.
pub const DEATH_HOLD: f64 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

    /// Starting step interval (C++ `delayForDifficulty()`).
    pub fn base_delay_ms(self) -> u32 {
        match self {
            Difficulty::Easy => 150,
            Difficulty::Normal => 120,
            Difficulty::Hard => 95,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
        }
    }
}

/// Step interval for a score: `max(55, base - (score / 8) * 4)`.
pub fn delay_ms(base: u32, score: u32) -> u32 {
    base.saturating_sub((score / SPEED_EVERY_POINTS) * SPEED_STEP_MS)
        .max(MIN_DELAY_MS)
}

/// The 1–10 speed level the HUD shows, with the C++ integer division.
/// Level 10 is only reached at the 55 ms floor.
pub fn speed_level(base: u32, delay: u32) -> u32 {
    let range = base.saturating_sub(MIN_DELAY_MS);
    if range == 0 {
        return 1;
    }
    (1 + 9 * base.saturating_sub(delay) / range).clamp(1, 10)
}

/// One frame of player intent. Turns are the direction keys pressed this
/// frame, in order.
#[derive(Clone, Debug, Default)]
pub struct Input {
    pub turns: Vec<Dir>,
    pub toggle_pause: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Playing,
    Paused,
    /// The death frame holds for the seconds left before `Over`.
    Dying(f64),
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndCause {
    /// The snake ran into itself.
    Cracked,
    /// There was no free interior cell left for the next pickup.
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A queued turn was applied on this step.
    Turned(Dir),
    /// The head moved to `head`; `wrapped` when it crossed an edge.
    Stepped {
        head: Pos,
        wrapped: bool,
    },
    Ate {
        kind: FoodKind,
        pos: Pos,
        points: u32,
    },
    /// The speed level went up to this value.
    SpeedUp(u32),
    /// The head hit the body at `at`.
    Died {
        at: Pos,
    },
    /// The floor is full.
    Completed,
    /// The death hold ended; show the results.
    Over,
    Paused(bool),
    Restarted,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    /// How many of each kind were eaten, indexed by `FoodKind::index()`.
    pub eaten: [u32; 8],
    /// Seconds of play, not counting pauses or the death hold.
    pub time: f64,
}

impl Stats {
    pub fn total_eaten(&self) -> u32 {
        self.eaten.iter().sum()
    }

    /// The most valuable kind eaten this run.
    pub fn best_find(&self) -> Option<FoodKind> {
        FoodKind::ALL
            .iter()
            .rev()
            .copied()
            .find(|k| self.eaten[k.index()] > 0)
    }
}

pub struct Game {
    difficulty: Difficulty,
    snake: VecDeque<Pos>,
    dir: Dir,
    turns: VecDeque<Dir>,
    foods: Vec<Food>,
    score: u32,
    best_at_start: u32,
    phase: Phase,
    cause: Option<EndCause>,
    /// Seconds banked toward the next step.
    clock: f64,
    /// The tail cell the last step left, for the renderer's slide.
    vacated: Option<Pos>,
    /// How many head stones have been laid this run, counting the start.
    laid: u64,
    stats: Stats,
    rng: Rng,
    events: Vec<Event>,
}

impl Game {
    /// A new run. `best` is the saved best score.
    pub fn new(difficulty: Difficulty, best: u32, seed: u64) -> Self {
        let mut game = Self {
            difficulty,
            snake: VecDeque::new(),
            dir: START_DIR,
            turns: VecDeque::new(),
            foods: Vec::new(),
            score: 0,
            best_at_start: best,
            phase: Phase::Playing,
            cause: None,
            clock: 0.0,
            vacated: None,
            laid: 0,
            stats: Stats::default(),
            rng: Rng::new(seed),
            events: Vec::new(),
        };
        game.reset();
        game
    }

    /// Play again in the same mode. The random sequence carries on.
    pub fn restart(&mut self, best: u32) {
        self.best_at_start = best;
        self.reset();
        self.events.push(Event::Restarted);
    }

    fn reset(&mut self) {
        self.snake = START.iter().copied().collect();
        self.dir = START_DIR;
        self.turns.clear();
        self.score = 0;
        self.phase = Phase::Playing;
        self.cause = None;
        self.clock = 0.0;
        self.vacated = None;
        self.laid = START.len() as u64;
        self.stats = Stats::default();
        self.foods.clear();
        self.refill_food();
    }

    pub fn update(&mut self, dt: f64, input: &Input) {
        if input.toggle_pause {
            match self.phase {
                Phase::Playing => {
                    self.phase = Phase::Paused;
                    self.events.push(Event::Paused(true));
                }
                Phase::Paused => {
                    self.phase = Phase::Playing;
                    self.events.push(Event::Paused(false));
                }
                _ => {}
            }
        }

        match self.phase {
            Phase::Playing => {
                for &turn in &input.turns {
                    self.queue_turn(turn);
                }
                self.stats.time += dt;
                self.clock += dt;
                let mut steps = 0;
                while self.phase == Phase::Playing {
                    // The interval comes from the score before this step,
                    // as in the C++ loop.
                    let interval = self.delay_secs();
                    if self.clock < interval {
                        break;
                    }
                    if steps == MAX_STEPS_PER_UPDATE {
                        self.clock = interval;
                        break;
                    }
                    self.clock -= interval;
                    self.step();
                    steps += 1;
                }
            }
            Phase::Dying(left) => {
                let left = left - dt;
                if left <= 0.0 {
                    self.phase = Phase::Over;
                    self.events.push(Event::Over);
                } else {
                    self.phase = Phase::Dying(left);
                }
            }
            Phase::Paused | Phase::Over => {}
        }
    }

    /// Queue a turn unless it repeats or reverses the last queued direction
    /// (or the current one when nothing is queued). Checking the queue, not
    /// just the current direction, stops two quick presses inside one step
    /// from folding the snake back onto its neck.
    fn queue_turn(&mut self, turn: Dir) -> bool {
        let last = self.turns.back().copied().unwrap_or(self.dir);
        if turn == last || turn == last.opposite() || self.turns.len() >= TURN_QUEUE {
            return false;
        }
        self.turns.push_back(turn);
        true
    }

    fn step(&mut self) {
        if let Some(turn) = self.turns.pop_front() {
            self.dir = turn;
            self.events.push(Event::Turned(turn));
        }

        let (head, wrapped) = self.snake[0].step(self.dir);
        let eating = self.foods.iter().position(|f| f.pos == head);
        if self.hits_body(head, eating.is_none()) {
            self.phase = Phase::Dying(DEATH_HOLD);
            self.cause = Some(EndCause::Cracked);
            self.events.push(Event::Died { at: head });
            return;
        }

        self.snake.push_front(head);
        self.laid += 1;
        self.vacated = if eating.is_some() {
            None
        } else {
            self.snake.pop_back()
        };
        self.events.push(Event::Stepped { head, wrapped });

        if let Some(i) = eating {
            let food = self.foods.swap_remove(i);
            let level_before = self.speed_level();
            let points = food.kind.points();
            self.score += points;
            self.stats.eaten[food.kind.index()] += 1;
            self.events.push(Event::Ate {
                kind: food.kind,
                pos: food.pos,
                points,
            });
            let level = self.speed_level();
            if level > level_before {
                self.events.push(Event::SpeedUp(level));
            }
            self.refill_food();
            // Only when no pickup is left and none can be placed is every
            // interior stone covered.
            if self.foods.is_empty() {
                self.phase = Phase::Dying(DEATH_HOLD);
                self.cause = Some(EndCause::Complete);
                self.events.push(Event::Completed);
            }
        }
    }

    /// C++ `Snake::hitsBody()`: with `ignore_tail` the last segment doesn't
    /// count, because it moves out of the way on this same step.
    fn hits_body(&self, pos: Pos, ignore_tail: bool) -> bool {
        let n = if ignore_tail {
            self.snake.len() - 1
        } else {
            self.snake.len()
        };
        self.snake.iter().take(n).any(|&p| p == pos)
    }

    /// Top the floor back up to [`PICKUPS`], each on a free interior cell
    /// away from the snake and the other pickups. Stops early if the floor
    /// is full.
    fn refill_food(&mut self) {
        while self.foods.len() < PICKUPS {
            let (snake, foods) = (&self.snake, &self.foods);
            let taken = |p: Pos| snake.contains(&p) || foods.iter().any(|f| f.pos == p);
            match food::place(&mut self.rng, taken) {
                Some(food) => self.foods.push(food),
                None => break,
            }
        }
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn difficulty(&self) -> Difficulty {
        self.difficulty
    }

    /// Head first.
    pub fn snake(&self) -> &VecDeque<Pos> {
        &self.snake
    }

    pub fn dir(&self) -> Dir {
        self.dir
    }

    /// The pickups on the floor, at most [`PICKUPS`].
    pub fn foods(&self) -> &[Food] {
        &self.foods
    }

    pub fn score(&self) -> u32 {
        self.score
    }

    /// The best score including this run so far.
    pub fn best(&self) -> u32 {
        self.best_at_start.max(self.score)
    }

    pub fn is_new_best(&self) -> bool {
        self.score > self.best_at_start
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn end_cause(&self) -> Option<EndCause> {
        self.cause
    }

    pub fn stats(&self) -> &Stats {
        &self.stats
    }

    pub fn vacated(&self) -> Option<Pos> {
        self.vacated
    }

    /// True once the snake has taken a step this run. Before that there is
    /// no previous cell to slide the head from.
    pub fn has_moved(&self) -> bool {
        self.laid > START.len() as u64
    }

    /// A number that stays with each body segment as the snake moves:
    /// segment `i` (0 = head) was the `stone_id(i)`-th stone laid. The
    /// renderer uses it to keep markings fixed on the body. `i == len` is the
    /// stone that was the tail before the last step.
    pub fn stone_id(&self, i: usize) -> u64 {
        self.laid.wrapping_sub(1 + i as u64)
    }

    pub fn delay_ms(&self) -> u32 {
        delay_ms(self.difficulty.base_delay_ms(), self.score)
    }

    pub fn delay_secs(&self) -> f64 {
        f64::from(self.delay_ms()) / 1000.0
    }

    pub fn speed_level(&self) -> u32 {
        speed_level(self.difficulty.base_delay_ms(), self.delay_ms())
    }

    /// How far the clock is toward the next step, 0 to 1, for drawing the
    /// head part-way between cells.
    pub fn step_progress(&self) -> f64 {
        match self.phase {
            Phase::Playing | Phase::Paused => (self.clock / self.delay_secs()).clamp(0.0, 1.0),
            Phase::Dying(_) | Phase::Over => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::grid::{HEIGHT, WIDTH};

    /// A Normal game with the floor cleared of pickups, so random ones
    /// can't get in a test's way. Tests place the ones they need.
    fn game() -> Game {
        let mut g = Game::new(Difficulty::Normal, 0, 1);
        g.foods.clear();
        g
    }

    fn input(turns: &[Dir]) -> Input {
        Input {
            turns: turns.to_vec(),
            toggle_pause: false,
        }
    }

    /// Advance exactly one step's worth of time.
    fn step(g: &mut Game, turns: &[Dir]) {
        let dt = g.delay_secs();
        g.update(dt, &input(turns));
    }

    fn set_snake(g: &mut Game, cells: &[(i32, i32)], dir: Dir) {
        g.snake = cells.iter().map(|&(x, y)| Pos::new(x, y)).collect();
        g.dir = dir;
        g.foods.clear();
    }

    fn head(g: &Game) -> Pos {
        g.snake[0]
    }

    #[test]
    fn starts_like_the_cpp_game() {
        let g = Game::new(Difficulty::Normal, 0, 1);
        let cells: Vec<Pos> = g.snake().iter().copied().collect();
        assert_eq!(cells, START);
        assert_eq!(g.dir(), Dir::Right);
        assert_eq!(g.score(), 0);
        assert!(!g.has_moved());
        assert_eq!(g.foods().len(), PICKUPS);
        for food in g.foods() {
            assert!(!food.pos.is_frame());
            assert!(!START.contains(&food.pos));
        }
    }

    #[test]
    fn delay_follows_the_cpp_curve() {
        assert_eq!(delay_ms(120, 0), 120);
        assert_eq!(delay_ms(120, 7), 120);
        assert_eq!(delay_ms(120, 8), 116);
        assert_eq!(delay_ms(120, 63), 92);
        assert_eq!(delay_ms(150, 100), 102);
        assert_eq!(delay_ms(95, 79), 59);
        assert_eq!(delay_ms(95, 80), 55);
        assert_eq!(delay_ms(95, 10_000), 55);
    }

    #[test]
    fn speed_level_matches_cpp_table() {
        let level = |d: Difficulty, score| {
            let base = d.base_delay_ms();
            speed_level(base, delay_ms(base, score))
        };
        use Difficulty::*;
        let table = [
            (Normal, 0, 1),
            (Normal, 15, 1),
            (Normal, 16, 2),
            (Normal, 32, 3),
            (Normal, 135, 9),
            (Normal, 136, 10),
            (Easy, 23, 1),
            (Easy, 24, 2),
            (Easy, 191, 9),
            (Easy, 192, 10),
            (Hard, 16, 2),
            (Hard, 24, 3),
            (Hard, 79, 9),
            (Hard, 80, 10),
            (Hard, 5_000, 10),
        ];
        for (d, score, want) in table {
            assert_eq!(level(d, score), want, "{d:?} score {score}");
        }
    }

    #[test]
    fn delay_uses_score_from_start_of_tick() {
        let mut g = game();
        g.score = 7;
        g.foods = vec![Food {
            pos: Pos::new(9, 10),
            kind: FoodKind::Egg,
        }];
        assert_eq!(g.delay_ms(), 120);
        step(&mut g, &[]);
        assert_eq!(g.score(), 8);
        assert_eq!(g.delay_ms(), 116);
        // The step was paid for at 120 ms, so nothing is left on the clock.
        assert!(g.clock.abs() < 1e-12, "clock {}", g.clock);
    }

    #[test]
    fn keypress_does_not_force_a_step() {
        let mut g = game();
        g.update(0.001, &input(&[Dir::Up]));
        assert_eq!(head(&g), START[0]);
        assert!(!g
            .take_events()
            .iter()
            .any(|e| matches!(e, Event::Stepped { .. })));
        // The turn waits for the clock.
        g.update(g.delay_secs(), &input(&[]));
        assert_eq!(head(&g), Pos::new(8, 9));
    }

    #[test]
    fn steps_follow_the_clock() {
        let mut g = game();
        g.update(0.119, &input(&[]));
        assert_eq!(head(&g), START[0]);
        g.update(0.002, &input(&[]));
        assert_eq!(head(&g), Pos::new(9, 10));
    }

    #[test]
    fn long_frames_run_at_most_three_steps() {
        let mut g = game();
        g.update(10.0, &input(&[]));
        assert_eq!(head(&g), Pos::new(11, 10));
    }

    #[test]
    fn wraps_each_axis_through_the_frame_band() {
        let mut g = game();
        set_snake(&mut g, &[(48, 10), (47, 10), (46, 10)], Dir::Right);
        step(&mut g, &[]);
        assert_eq!(head(&g), Pos::new(WIDTH - 1, 10));
        step(&mut g, &[]);
        assert_eq!(head(&g), Pos::new(0, 10));
        assert!(g.take_events().contains(&Event::Stepped {
            head: Pos::new(0, 10),
            wrapped: true
        }));

        set_snake(&mut g, &[(5, 0), (5, 1), (5, 2)], Dir::Up);
        step(&mut g, &[]);
        assert_eq!(head(&g), Pos::new(5, HEIGHT - 1));
    }

    #[test]
    fn may_follow_own_tail_unless_eating() {
        // A 2×2 loop: the head moves into the cell the tail is leaving.
        let cells = [(5, 5), (5, 6), (6, 6), (6, 5)];
        let mut g = game();
        set_snake(&mut g, &cells, Dir::Right);
        step(&mut g, &[]);
        assert_eq!(g.phase(), Phase::Playing);
        assert_eq!(head(&g), Pos::new(6, 5));

        // If it also eats there, the tail stays put and the head hits it.
        let mut g = game();
        set_snake(&mut g, &cells, Dir::Right);
        g.foods = vec![Food {
            pos: Pos::new(6, 5),
            kind: FoodKind::Egg,
        }];
        step(&mut g, &[]);
        assert!(matches!(g.phase(), Phase::Dying(_)));
    }

    #[test]
    fn eating_grows_by_exactly_one() {
        let mut g = game();
        g.foods = vec![Food {
            pos: Pos::new(9, 10),
            kind: FoodKind::Laurel,
        }];
        step(&mut g, &[]);
        assert_eq!(g.snake().len(), 4);
        assert_eq!(g.score(), 15);
        assert_eq!(g.stats().eaten[FoodKind::Laurel.index()], 1);
        assert_eq!(g.vacated(), None);
        let events = g.take_events();
        assert!(events.contains(&Event::Ate {
            kind: FoodKind::Laurel,
            pos: Pos::new(9, 10),
            points: 15
        }));
        // 15 points is not yet 16, so no speed-up on Normal.
        assert!(!events.iter().any(|e| matches!(e, Event::SpeedUp(_))));

        // The eaten pickup is replaced; the floor is back to full.
        assert_eq!(g.foods().len(), PICKUPS);
        for food in g.foods() {
            assert!(!g.snake().contains(&food.pos));
        }
        g.foods.clear();
        step(&mut g, &[]);
        assert_eq!(g.snake().len(), 4);
        assert_eq!(g.vacated(), Some(Pos::new(6, 10)));
    }

    #[test]
    fn stone_ids_move_with_the_body() {
        let mut g = game();
        g.foods.clear();
        let before: Vec<(Pos, u64)> = (0..3).map(|i| (g.snake()[i], g.stone_id(i))).collect();
        step(&mut g, &[]);
        // Each surviving segment keeps its id one place further back.
        for (i, &old) in before.iter().take(2).enumerate() {
            assert_eq!((g.snake()[i + 1], g.stone_id(i + 1)), old);
        }
        assert_eq!(g.stone_id(3), before[2].1);
    }

    #[test]
    fn crossing_a_multiple_of_8_reports_the_speed_up() {
        let mut g = game();
        g.score = 10;
        g.foods = vec![Food {
            pos: Pos::new(9, 10),
            kind: FoodKind::Fish,
        }];
        step(&mut g, &[]);
        assert!(g.take_events().contains(&Event::SpeedUp(2)));
    }

    #[test]
    fn self_hit_ends_the_run() {
        let mut g = game();
        set_snake(&mut g, &[(6, 5), (6, 6), (5, 6), (5, 5), (5, 4)], Dir::Up);
        step(&mut g, &[Dir::Left]);
        assert_eq!(g.phase(), Phase::Dying(DEATH_HOLD));
        assert_eq!(g.end_cause(), Some(EndCause::Cracked));
        assert!(g
            .take_events()
            .contains(&Event::Died { at: Pos::new(5, 5) }));
        // The snake holds still on the death frame.
        assert_eq!(head(&g), Pos::new(6, 5));

        g.update(DEATH_HOLD / 2.0, &input(&[]));
        assert!(matches!(g.phase(), Phase::Dying(_)));
        g.update(DEATH_HOLD, &input(&[]));
        assert_eq!(g.phase(), Phase::Over);
        assert_eq!(g.take_events(), [Event::Over]);
    }

    #[test]
    fn reversal_rejected_against_last_queued_turn() {
        let mut g = game();
        step(&mut g, &[Dir::Left]);
        assert_eq!(head(&g), Pos::new(9, 10));

        // Up then Down inside one step: Down reverses the queued Up.
        let mut g = game();
        g.update(0.001, &input(&[Dir::Up, Dir::Down]));
        step(&mut g, &[]);
        step(&mut g, &[]);
        assert_eq!(head(&g), Pos::new(8, 8));
        assert_eq!(g.phase(), Phase::Playing);
    }

    #[test]
    fn two_quick_turns_apply_on_consecutive_ticks() {
        // Moving right, Up and Left inside one step would reverse onto the
        // neck if both applied at once. Queued, they make a clean U-turn.
        let mut g = game();
        g.update(0.001, &input(&[Dir::Up, Dir::Left]));
        step(&mut g, &[]);
        assert_eq!(head(&g), Pos::new(8, 9));
        step(&mut g, &[]);
        assert_eq!(head(&g), Pos::new(7, 9));
        assert_eq!(g.phase(), Phase::Playing);
        let turns: Vec<Event> = g
            .take_events()
            .into_iter()
            .filter(|e| matches!(e, Event::Turned(_)))
            .collect();
        assert_eq!(turns, [Event::Turned(Dir::Up), Event::Turned(Dir::Left)]);
    }

    #[test]
    fn turn_queue_caps_at_two() {
        let mut g = game();
        g.update(0.001, &input(&[Dir::Up, Dir::Left, Dir::Down]));
        step(&mut g, &[]);
        step(&mut g, &[]);
        step(&mut g, &[]);
        assert_eq!(head(&g), Pos::new(6, 9));
    }

    #[test]
    fn repeating_the_current_direction_is_ignored() {
        let mut g = game();
        g.update(0.001, &input(&[Dir::Right, Dir::Up]));
        step(&mut g, &[]);
        assert_eq!(head(&g), Pos::new(8, 9));
    }

    #[test]
    fn pause_freezes_the_step_clock() {
        let mut g = game();
        g.update(0.05, &input(&[]));
        g.update(
            0.0,
            &Input {
                turns: vec![],
                toggle_pause: true,
            },
        );
        assert_eq!(g.phase(), Phase::Paused);
        let progress = g.step_progress();
        g.update(5.0, &input(&[Dir::Up]));
        assert_eq!(head(&g), START[0]);
        assert_eq!(g.step_progress(), progress);
        assert!((g.stats().time - 0.05).abs() < 1e-12);

        g.update(
            0.0,
            &Input {
                turns: vec![],
                toggle_pause: true,
            },
        );
        assert_eq!(g.phase(), Phase::Playing);
        assert_eq!(g.take_events(), [Event::Paused(true), Event::Paused(false)]);
        // The Up pressed while paused was dropped.
        g.update(0.08, &input(&[]));
        assert_eq!(head(&g), Pos::new(9, 10));
    }

    #[test]
    fn restart_keeps_difficulty_and_resets_stats() {
        let mut g = Game::new(Difficulty::Hard, 40, 5);
        g.foods = vec![Food {
            pos: Pos::new(8, 9),
            kind: FoodKind::Aureus,
        }];
        step(&mut g, &[Dir::Up, Dir::Left]);
        assert_eq!(g.score(), 13);
        g.restart(50);
        assert_eq!(g.difficulty(), Difficulty::Hard);
        assert_eq!(g.score(), 0);
        assert_eq!(g.best(), 50);
        assert_eq!(*g.stats(), Stats::default());
        assert_eq!(g.snake().iter().copied().collect::<Vec<_>>(), START);
        assert_eq!(g.dir(), Dir::Right);
        assert!(g.take_events().contains(&Event::Restarted));
        // The old queued turn is gone.
        step(&mut g, &[]);
        assert_eq!(head(&g), Pos::new(9, 10));
    }

    #[test]
    fn best_counts_this_run_and_new_best_is_strict() {
        let mut g = Game::new(Difficulty::Normal, 15, 1);
        g.foods = vec![Food {
            pos: Pos::new(9, 10),
            kind: FoodKind::Laurel,
        }];
        step(&mut g, &[]);
        assert_eq!(g.best(), 15);
        assert!(!g.is_new_best());
        g.foods = vec![Food {
            pos: Pos::new(10, 10),
            kind: FoodKind::Egg,
        }];
        step(&mut g, &[]);
        assert_eq!(g.best(), 16);
        assert!(g.is_new_best());
    }

    #[test]
    fn stats_track_finds_and_time() {
        let mut g = game();
        g.foods = vec![Food {
            pos: Pos::new(9, 10),
            kind: FoodKind::Fig,
        }];
        step(&mut g, &[]);
        g.foods = vec![Food {
            pos: Pos::new(10, 10),
            kind: FoodKind::Egg,
        }];
        step(&mut g, &[]);
        assert_eq!(g.stats().total_eaten(), 2);
        assert_eq!(g.stats().best_find(), Some(FoodKind::Fig));
        assert!((g.stats().time - 0.24).abs() < 1e-9);
    }

    #[test]
    fn pickups_never_share_a_cell_or_sit_on_the_snake() {
        let mut g = Game::new(Difficulty::Normal, 0, 9);
        for _ in 0..500 {
            // Put a pickup right ahead and eat it.
            let (ahead, _) = g.snake()[0].step(g.dir());
            g.foods.retain(|f| f.pos != ahead);
            g.foods.push(Food {
                pos: ahead,
                kind: FoodKind::Egg,
            });
            step(&mut g, &[]);
            if g.phase() != Phase::Playing {
                break;
            }
            let foods = g.foods();
            assert_eq!(foods.len(), PICKUPS);
            for (i, a) in foods.iter().enumerate() {
                assert!(!a.pos.is_frame());
                assert!(!g.snake().contains(&a.pos));
                assert!(foods[i + 1..].iter().all(|b| b.pos != a.pos));
            }
        }
    }

    #[test]
    fn a_full_floor_keeps_the_pickups_already_down() {
        // Two free cells: one pickup is eaten, the other stays, and the run
        // goes on because there is still something to eat.
        let mut g = game();
        let (a, b) = (Pos::new(48, 20), Pos::new(1, 1));
        let head = Pos::new(47, 20);
        let mut cells = vec![head];
        for y in 1..HEIGHT - 1 {
            for x in 1..WIDTH - 1 {
                let p = Pos::new(x, y);
                if p != a && p != b && p != head {
                    cells.push(p);
                }
            }
        }
        g.snake = cells.into_iter().collect();
        g.dir = Dir::Right;
        g.foods = vec![
            Food {
                pos: a,
                kind: FoodKind::Egg,
            },
            Food {
                pos: b,
                kind: FoodKind::Fig,
            },
        ];
        step(&mut g, &[]);
        assert_eq!(
            g.foods(),
            [Food {
                pos: b,
                kind: FoodKind::Fig
            }]
        );
        assert_eq!(g.phase(), Phase::Playing);
    }

    #[test]
    fn full_floor_ends_as_complete() {
        let mut g = game();
        let last = Pos::new(48, 20);
        let head = Pos::new(47, 20);
        let mut cells = vec![head];
        for y in 1..HEIGHT - 1 {
            for x in 1..WIDTH - 1 {
                let p = Pos::new(x, y);
                if p != last && p != head {
                    cells.push(p);
                }
            }
        }
        g.snake = cells.into_iter().collect();
        g.dir = Dir::Right;
        g.foods = vec![Food {
            pos: last,
            kind: FoodKind::Egg,
        }];
        step(&mut g, &[]);
        assert!(g.foods().is_empty());
        assert_eq!(g.end_cause(), Some(EndCause::Complete));
        assert!(matches!(g.phase(), Phase::Dying(_)));
        assert!(g.take_events().contains(&Event::Completed));
    }
}
