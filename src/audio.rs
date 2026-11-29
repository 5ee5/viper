//! Plays the synthesized sounds in answer to game events, and mixes the
//! music stems. This is the only module that uses `macroquad::audio`.

use std::collections::HashMap;

use macroquad::audio::{
    load_sound_from_bytes, play_sound, set_sound_volume, PlaySoundParams, Sound,
};
use viper::core::food::FoodKind;
use viper::core::game::Event;
use viper::music::{self, Mood, STEMS};
use viper::synth::{self, Sfx};

/// Overall music level under the effects.
const MUSIC_VOLUME: f32 = 0.5;
/// How fast a stem fades toward its target, in volume per second.
const FADE_RATE: f32 = 1.5;

pub struct Audio {
    sounds: HashMap<Sfx, Sound>,
    /// The music stems, all started together and looping; empty if any
    /// failed to load, so the layers can never drift apart.
    stems: Vec<Sound>,
    stem_volume: [f32; STEMS],
    muted: bool,
    music_on: bool,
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
        let mut stems = Vec::new();
        for stem in music::render_stems() {
            match load_sound_from_bytes(&synth::to_wav(&stem)).await {
                Ok(sound) => stems.push(sound),
                Err(err) => {
                    eprintln!("viper: could not load the music: {err}");
                    stems.clear();
                    break;
                }
            }
        }
        // Start every stem on the same frame, silent; the mix fades them up.
        for stem in &stems {
            play_sound(
                stem,
                PlaySoundParams {
                    looped: true,
                    volume: 0.0,
                },
            );
        }
        Self {
            sounds,
            stems,
            stem_volume: [0.0; STEMS],
            muted: false,
            music_on: true,
        }
    }

    pub fn toggle_music(&mut self) {
        self.music_on = !self.music_on;
    }

    /// Fade each stem toward the level the mood asks for.
    pub fn update_music(&mut self, dt: f32, mood: Mood) {
        let targets = if self.muted || !self.music_on {
            [0.0; STEMS]
        } else {
            music::target_mix(mood)
        };
        for (i, stem) in self.stems.iter().enumerate() {
            let target = targets[i] * MUSIC_VOLUME;
            let current = self.stem_volume[i];
            let step = FADE_RATE * dt;
            let next = if current < target {
                (current + step).min(target)
            } else {
                (current - step).max(target)
            };
            if next != current {
                set_sound_volume(stem, next);
                self.stem_volume[i] = next;
            }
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
