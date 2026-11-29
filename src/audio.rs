//! Plays the synthesized sounds in answer to game events. This is the only
//! module that uses `macroquad::audio`.

use std::collections::HashMap;

use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};
use viper::core::food::FoodKind;
use viper::core::game::Event;
use viper::synth::{self, Sfx};

pub struct Audio {
    sounds: HashMap<Sfx, Sound>,
    muted: bool,
}

impl Audio {
    /// Render and load every effect. A sound that fails to load is skipped,
    /// so a machine without audio still runs the game.
    pub async fn load() -> Self {
        let mut sounds = HashMap::new();
        for sfx in Sfx::all() {
            let wav = synth::to_wav(&synth::render(sfx));
            match load_sound_from_bytes(&wav).await {
                Ok(sound) => {
                    sounds.insert(sfx, sound);
                }
                Err(err) => eprintln!("viper: could not load sound {sfx:?}: {err}"),
            }
        }
        Self {
            sounds,
            muted: false,
        }
    }

    pub fn muted(&self) -> bool {
        self.muted
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
    }

    pub fn play(&self, sfx: Sfx) {
        if self.muted {
            return;
        }
        if let Some(sound) = self.sounds.get(&sfx) {
            play_sound(
                sound,
                PlaySoundParams {
                    looped: false,
                    volume: volume(sfx),
                },
            );
        }
    }

    pub fn handle(&self, events: &[Event]) {
        for event in events {
            match *event {
                Event::Turned(_) => self.play(Sfx::Tap),
                Event::Ate { kind, .. } => {
                    self.play(Sfx::Pluck(kind));
                    if kind == FoodKind::Laurel {
                        self.play(Sfx::Horn);
                    }
                }
                Event::SpeedUp(_) => self.play(Sfx::Sistrum),
                Event::Died { .. } => self.play(Sfx::Crack),
                Event::Completed => self.play(Sfx::Complete),
                Event::Over => self.play(Sfx::Slab),
                Event::Restarted => self.play(Sfx::Start),
                Event::Stepped { .. } | Event::Paused(_) => {}
            }
        }
    }
}

/// Mix levels: turns are frequent, so they sit well back.
fn volume(sfx: Sfx) -> f32 {
    match sfx {
        Sfx::Tap => 0.45,
        Sfx::Tick => 0.5,
        Sfx::Pluck(_) => 0.8,
        Sfx::Horn => 0.7,
        Sfx::Sistrum => 0.6,
        Sfx::Crack => 0.9,
        Sfx::Slab => 0.8,
        Sfx::Start => 0.7,
        Sfx::Complete => 0.8,
    }
}
