//! Viper: a Snake game laid as a Roman floor mosaic.
//!
//! This file owns the window, the screen flow (menu, play, results) and the
//! wiring between the headless core and the input, drawing and saving.

mod audio;
mod fx;
mod input;
mod pickups;
mod render;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use macroquad::miniquad::conf::{LinuxBackend, Platform};
use macroquad::prelude::*;
use viper::core::game::{Difficulty, Event, Game, Phase};
use viper::music::Mood;
use viper::save;
use viper::synth::Sfx;

use audio::Audio;
use input::Controls;
use render::{Fonts, Renderer};

fn window_conf() -> Conf {
    Conf {
        window_title: "Viper".to_owned(),
        window_width: 1280,
        window_height: 760,
        high_dpi: true,
        sample_count: 4,
        window_resizable: true,
        platform: Platform {
            linux_backend: LinuxBackend::X11WithWaylandFallback,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub enum Screen {
    /// Choosing a difficulty; the index into `Difficulty::ALL`.
    Menu {
        selected: usize,
    },
    Play(Box<Game>),
}

struct App {
    screen: Screen,
    /// The last mode played, so the menu opens on it.
    difficulty: Difficulty,
    best: u32,
    best_path: Option<PathBuf>,
    seed: u64,
    quit: bool,
    controls: Controls,
    /// Sounds for things the core doesn't see, like menu moves.
    cues: Vec<Sfx>,
}

impl App {
    fn new() -> Self {
        let best_path = save::best_path();
        let best = best_path.as_deref().map_or(0, save::load);
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        Self {
            screen: Screen::Menu { selected: 1 },
            difficulty: Difficulty::Normal,
            best,
            best_path,
            seed,
            quit: false,
            controls: Controls::new(),
            cues: Vec::new(),
        }
    }

    fn next_seed(&mut self) -> u64 {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        self.seed
    }

    fn update(&mut self, dt: f64) -> Vec<Event> {
        let mut start = None;
        let mut to_menu = false;
        let mut events = Vec::new();

        let pause_button = match &self.screen {
            Screen::Play(game) if matches!(game.phase(), Phase::Playing | Phase::Paused) => {
                self.controls.pause_button()
            }
            _ => None,
        };
        self.controls.poll(pause_button);

        match &mut self.screen {
            Screen::Menu { selected } => {
                let n = Difficulty::ALL.len();
                if self.controls.menu_up() {
                    *selected = (*selected + n - 1) % n;
                    self.cues.push(Sfx::Tick);
                }
                if self.controls.menu_down() {
                    *selected = (*selected + 1) % n;
                    self.cues.push(Sfx::Tick);
                }
                if self.controls.confirm() {
                    start = Some(Difficulty::ALL[*selected]);
                    self.cues.push(Sfx::Start);
                } else if is_key_pressed(KeyCode::Q) {
                    self.quit = true;
                }
            }
            Screen::Play(game) => match game.phase() {
                Phase::Over => {
                    // On touch, a tap plays again and back goes to the menu.
                    if is_key_pressed(KeyCode::R) || self.controls.tapped() {
                        game.restart(self.best);
                    } else if input::pressed(&[KeyCode::Enter, KeyCode::KpEnter, KeyCode::Escape])
                        || self.controls.back()
                    {
                        to_menu = true;
                        self.cues.push(Sfx::Tick);
                    } else if is_key_pressed(KeyCode::Q) {
                        self.quit = true;
                    }
                    events = game.take_events();
                }
                Phase::Paused if is_key_pressed(KeyCode::Q) => self.quit = true,
                phase => {
                    let mut input = self.controls.game_input();
                    // A tap anywhere carries on from the pause screen.
                    if phase == Phase::Paused && self.controls.tapped() {
                        input.toggle_pause = true;
                    }
                    game.update(dt, &input);
                    events = game.take_events();
                }
            },
        }

        for event in &events {
            if matches!(event, Event::Died { .. } | Event::Completed) {
                self.save_best();
            }
        }

        if let Some(difficulty) = start {
            // The game is built now but first updated next frame, so the
            // key that started it isn't also read as game input.
            self.difficulty = difficulty;
            let seed = self.next_seed();
            self.screen = Screen::Play(Box::new(Game::new(difficulty, self.best, seed)));
        } else if to_menu {
            self.screen = Screen::Menu {
                selected: Difficulty::ALL
                    .iter()
                    .position(|&d| d == self.difficulty)
                    .unwrap_or(1),
            };
        }
        events
    }

    fn mood(&self) -> Mood {
        match &self.screen {
            Screen::Menu { .. } => Mood::Menu,
            Screen::Play(game) => match game.phase() {
                Phase::Playing => Mood::Playing {
                    speed_level: game.speed_level(),
                },
                Phase::Paused => Mood::Paused,
                Phase::Dying(_) | Phase::Over => Mood::Over,
            },
        }
    }

    /// Save the current run's score if it beats the saved best.
    fn save_best(&mut self) {
        if let Screen::Play(game) = &self.screen {
            let score = game.score();
            if score > self.best {
                self.best = score;
                if let Some(path) = &self.best_path {
                    if let Err(err) = save::save_if_higher(path, score) {
                        eprintln!(
                            "viper: could not save best score to {}: {err}",
                            path.display()
                        );
                    }
                }
            }
        }
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    prevent_quit();
    let mut app = App::new();
    let reduced_motion = std::env::var("VIPER_REDUCED_MOTION").is_ok_and(|v| v == "1");
    let touch = viper::platform::is_touch_device();
    let mut renderer = Renderer::new(Fonts::load(), reduced_motion, touch);
    let mut audio = Audio::load().await;

    loop {
        let dt = f64::from(get_frame_time().min(0.05));
        if is_key_pressed(KeyCode::M) {
            audio.toggle_mute();
        }
        if is_key_pressed(KeyCode::N) {
            audio.toggle_music();
        }
        let events = app.update(dt);
        renderer.handle(&events);
        audio.handle(&events);
        for cue in app.cues.drain(..) {
            audio.play(cue);
        }
        audio.update_music(dt as f32, app.mood());

        if app.quit || is_quit_requested() {
            app.save_best();
            break;
        }

        let pause_button = app.controls.pause_button();
        renderer.draw(&app.screen, app.best, audio.muted(), pause_button, dt);
        next_frame().await;
    }
}
