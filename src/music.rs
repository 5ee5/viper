//! The music: an original courtyard dance in D Dorian, 3/4 at 120 beats a
//! minute, sixteen bars long. It is synthesized at startup as four stems
//! that loop together and are faded in as the speed level climbs:
//!
//! 0. Lyre: plucked arpeggios through the chords. Always playing.
//! 1. Aulos: the double-reed tune, from speed II.
//! 2. Frame drum: a low "dum" on the downbeat, "tek" slaps after, from IV.
//! 3. Sistrum: a light metal shimmer on the eighths, from VII.
//!
//! macroquad's mixer (quad-snd 0.2.8) misplaces up to one audio buffer,
//! about 93 ms, each time a looped sound wraps. So the tune ends on a
//! breath: the last bar holds one note and then rests, and every stem is
//! rotated so the loop point sits inside that rest, with silence on both
//! sides. A glitch there falls on silence and can't be heard.

use crate::synth::{lp_coef, metal, noise_burst, pluck, thump, Noise, RATE};

pub const EIGHTH: f32 = 0.25;
pub const BAR: f32 = EIGHTH * 6.0;
pub const BARS: usize = 16;
pub const LOOP_SECS: f32 = BAR * BARS as f32;
/// How far the stems are rotated, so the loop point lands in the rest.
const SEAM_SHIFT: f32 = 0.3;

pub const STEMS: usize = 4;

/// Overall music level under the effects. With every stem up, the music
/// peaks a little under 0.5, so a loud effect on top doesn't clip.
pub const MUSIC_VOLUME: f32 = 0.35;

/// The chord under each bar, as (root, quality) in D Dorian.
#[derive(Clone, Copy)]
enum Chord {
    Dm,
    C,
    G,
    F,
    Am,
}

impl Chord {
    /// Arpeggio tones in the lyre's register: root, fifth, octave, tenth.
    fn tones(self) -> [&'static str; 4] {
        match self {
            Chord::Dm => ["D3", "A3", "D4", "F4"],
            Chord::C => ["C3", "G3", "C4", "E4"],
            Chord::G => ["G2", "D3", "G3", "B3"],
            Chord::F => ["F2", "C3", "F3", "A3"],
            Chord::Am => ["A2", "E3", "A3", "C4"],
        }
    }
}

const PROGRESSION: [Chord; BARS] = [
    Chord::Dm,
    Chord::C,
    Chord::Dm,
    Chord::G,
    Chord::F,
    Chord::C,
    Chord::Dm,
    Chord::Am,
    Chord::Dm,
    Chord::C,
    Chord::F,
    Chord::G,
    Chord::Dm,
    Chord::C,
    Chord::Am,
    Chord::Dm,
];

/// The aulos tune, one bar per string, six eighth-note slots a bar.
/// A note name starts a note, `_` holds the one before, `-` rests.
#[rustfmt::skip]
const MELODY: [&str; BARS] = [
    "A4 _  D5 _  E5 F5",
    "G5 _  E5 _  C5 _",
    "D5 _  _  _  A4 _",
    "B4 _  D5 _  G4 _",
    "A4 _  C5 _  F5 _",
    "E5 _  D5 C5 D5 E5",
    "F5 _  E5 _  D5 _",
    "C5 _  A4 _  _  -",
    "D5 _  F5 _  A5 _",
    "G5 _  E5 _  C5 _",
    "F5 _  E5 _  D5 C5",
    "B4 _  D5 _  G5 _",
    "A5 _  G5 F5 E5 D5",
    "E5 _  C5 _  G4 _",
    "A4 _  C5 _  E5 _",
    "D5 _  _  -  -  -",
];

/// Frequency of a note name like `A4`, `C5` or `F#3`.
pub fn note_freq(name: &str) -> Option<f32> {
    let mut chars = name.chars();
    let letter = chars.next()?;
    let rest: String = chars.collect();
    let (sharp, octave) = match rest.strip_prefix('#') {
        Some(o) => (1, o),
        None => (0, rest.as_str()),
    };
    let octave: i32 = octave.parse().ok()?;
    let step = match letter {
        'C' => -9,
        'D' => -7,
        'E' => -5,
        'F' => -4,
        'G' => -2,
        'A' => 0,
        'B' => 2,
        _ => return None,
    };
    let semis = step + sharp + (octave - 4) * 12;
    Some(440.0 * 2f32.powf(semis as f32 / 12.0))
}

/// The tune as (start in eighths from the loop start, length in eighths,
/// frequency).
fn melody_notes() -> Vec<(usize, usize, f32)> {
    let mut notes: Vec<(usize, usize, f32)> = Vec::new();
    let mut open = false;
    for (bar, line) in MELODY.iter().enumerate() {
        for (slot, token) in line.split_whitespace().enumerate() {
            let at = bar * 6 + slot;
            match token {
                "_" if open => notes.last_mut().expect("open note").1 += 1,
                "_" | "-" => open = false,
                name => {
                    let f = note_freq(name).unwrap_or_else(|| panic!("bad note {name}"));
                    notes.push((at, 1, f));
                    open = true;
                }
            }
        }
    }
    notes
}

/// Render the four stems, each exactly one loop long.
pub fn render_stems() -> [Vec<f32>; STEMS] {
    let len = (LOOP_SECS * RATE as f32) as usize;
    let mut stems: [Vec<f32>; STEMS] = std::array::from_fn(|_| vec![0.0; len]);
    let [lyre, aulos_stem, drum, sistrum] = &mut stems;

    // Lyre: root, fifth, octave, tenth, octave, fifth on the eighths. The
    // last bar only sounds its root, then the tune breathes.
    for (bar, chord) in PROGRESSION.iter().enumerate() {
        let t = chord.tones();
        let pattern = [t[0], t[1], t[2], t[3], t[2], t[1]];
        let last = bar == BARS - 1;
        for (slot, name) in pattern.iter().enumerate() {
            if last && slot > 0 {
                break;
            }
            let start = bar as f32 * BAR + slot as f32 * EIGHTH;
            let f = note_freq(name).expect("chord tone");
            let accent = if slot == 0 { 1.0 } else { 0.7 };
            let decay = if last { 0.55 } else { 0.8 };
            pluck(lyre, start, f, decay, 0.45, accent, (bar * 6 + slot) as u32);
        }
    }

    for (start, length, freq) in melody_notes() {
        let dur = length as f32 * EIGHTH - 0.04;
        aulos(aulos_stem, start as f32 * EIGHTH, freq, dur, 0.8);
    }

    // Frame drum: dum on one, tek on two and three, a ghost tek before the
    // next bar.
    for bar in 0..BARS {
        let b = bar as f32 * BAR;
        thump(drum, b, 120.0, 62.0, 0.35, 1.0);
        noise_burst(drum, b, 0.03, 1_200.0, 60.0, 0.4, 500 + bar as u32);
        if bar == BARS - 1 {
            break;
        }
        for (k, beat) in [2.0, 4.0, 5.0].into_iter().enumerate() {
            let vol = if k == 2 { 0.35 } else { 0.7 };
            let seed = 600 + (bar * 3 + k) as u32;
            noise_burst(drum, b + beat * EIGHTH, 0.05, 3_500.0, 700.0, vol, seed);
        }
    }

    // Sistrum: a shimmer on every eighth, stronger on the beats.
    for bar in 0..BARS - 1 {
        for slot in 0..6 {
            let vol = if slot % 2 == 0 { 0.5 } else { 0.25 };
            let start = bar as f32 * BAR + slot as f32 * EIGHTH;
            metal(sistrum, start, vol, 800 + (bar * 6 + slot) as u32);
        }
    }

    for stem in &mut stems {
        normalize(stem, 0.8);
        rotate_into_rest(stem);
    }
    stems
}

/// An aulos note: two slightly detuned reeds, buzzy but softened by a
/// low-pass, with breath noise and a vibrato that blooms as the note holds.
fn aulos(out: &mut [f32], start: f32, freq: f32, dur: f32, vol: f32) {
    let from = (start * RATE as f32) as usize;
    let len = (dur * RATE as f32) as usize;
    let release = (0.05 * RATE as f32) as usize;
    let a = lp_coef(2_000.0);
    let mut lp = 0.0;
    let (mut p1, mut p2) = (0.0f32, 0.31f32);
    let mut breath = Noise::new((freq * 10.0) as u32 ^ from as u32);
    for (i, slot) in out.iter_mut().skip(from).take(len + release).enumerate() {
        let t = i as f32 / RATE as f32;
        let vib = 1.0 + 0.007 * (t * 5.2 * std::f32::consts::TAU).sin() * (t / 0.3).min(1.0);
        p1 = (p1 + freq * vib * 1.0023 / RATE as f32).fract();
        p2 = (p2 + freq * vib * 0.9977 / RATE as f32).fract();
        // A narrow pulse sounds reedy.
        let reed = |p: f32| if p < 0.3 { 1.0 } else { -0.43 };
        let raw = reed(p1) + reed(p2) + breath.next() * 0.12;
        lp += (raw - lp) * a;
        let attack = (t / 0.03).min(1.0);
        let tail = if i > len {
            1.0 - (i - len) as f32 / release as f32
        } else {
            1.0
        };
        *slot += lp * 0.5 * attack * tail * vol;
    }
}

fn normalize(stem: &mut [f32], peak: f32) {
    let max = stem.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if max > 0.0 {
        let k = peak / max;
        for s in stem.iter_mut() {
            *s *= k;
        }
    }
}

/// Rotate the stem later by [`SEAM_SHIFT`], so it starts and ends inside
/// the closing rest.
fn rotate_into_rest(stem: &mut [f32]) {
    let shift = (SEAM_SHIFT * RATE as f32) as usize;
    stem.rotate_right(shift);
}

/// What the music is doing, from the screen and the game phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Menu,
    Playing {
        speed_level: u32,
    },
    Paused,
    /// Dying or showing results.
    Over,
}

/// Target volume (0..1) for each stem.
pub fn target_mix(mood: Mood) -> [f32; STEMS] {
    match mood {
        Mood::Menu => [0.8, 0.0, 0.0, 0.0],
        Mood::Paused => [0.4, 0.0, 0.0, 0.0],
        Mood::Over => [0.3, 0.0, 0.0, 0.0],
        Mood::Playing { speed_level } => {
            let on = |from: u32| if speed_level >= from { 1.0 } else { 0.0 };
            [1.0, on(2) * 0.9, on(4) * 0.8, on(7) * 0.5]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn max_abs(s: &[f32]) -> f32 {
        s.iter().fold(0.0f32, |m, v| m.max(v.abs()))
    }

    #[test]
    fn note_names_give_concert_pitch() {
        let close = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(close(note_freq("A4").unwrap(), 440.0));
        assert!(close(note_freq("D4").unwrap(), 293.66));
        assert!(close(note_freq("A5").unwrap(), 880.0));
        assert!(close(note_freq("F#3").unwrap(), 185.0));
        assert!(note_freq("H4").is_none());
    }

    #[test]
    fn melody_fits_its_bars_and_never_overlaps() {
        for line in MELODY {
            assert_eq!(line.split_whitespace().count(), 6, "{line}");
        }
        let notes = melody_notes();
        for pair in notes.windows(2) {
            let (start, len, _) = pair[0];
            assert!(start + len <= pair[1].0, "{pair:?}");
        }
        for &(start, len, f) in &notes {
            assert!(start + len <= BARS * 6);
            assert!((290.0..=900.0).contains(&f), "aulos out of range: {f}");
        }
        // The last bar holds one note then rests, for the loop seam.
        let (start, len, _) = *notes.last().unwrap();
        assert!(start + len <= BARS * 6 - 3);
    }

    #[test]
    fn stems_are_exactly_one_loop_long_and_clean() {
        let len = (LOOP_SECS * RATE as f32) as usize;
        for (i, stem) in render_stems().iter().enumerate() {
            assert_eq!(stem.len(), len, "stem {i}");
            assert!(stem.iter().all(|v| v.is_finite()), "stem {i}");
            let peak = max_abs(stem);
            assert!((0.5..=1.0).contains(&peak), "stem {i} peak {peak}");
        }
    }

    #[test]
    fn loop_seam_sits_in_silence() {
        // At least 100 ms of near-silence on each side of the loop point in
        // every stem, so quad-snd's wrap glitch can't be heard.
        let edge = (0.1 * RATE as f32) as usize;
        for (i, stem) in render_stems().iter().enumerate() {
            let head = max_abs(&stem[..edge]);
            let tail = max_abs(&stem[stem.len() - edge..]);
            assert!(head < 0.003, "stem {i} starts at {head}");
            assert!(tail < 0.003, "stem {i} ends at {tail}");
        }
    }

    #[test]
    fn mix_builds_with_level() {
        let active = |level| {
            target_mix(Mood::Playing { speed_level: level })
                .iter()
                .filter(|&&v| v > 0.0)
                .count()
        };
        assert_eq!(active(1), 1);
        for level in 1..10 {
            assert!(active(level) <= active(level + 1));
        }
        assert_eq!(active(10), STEMS);
        // Pausing and dying fall back to the lyre alone.
        for mood in [Mood::Paused, Mood::Over, Mood::Menu] {
            let mix = target_mix(mood);
            assert!(mix[0] > 0.0 && mix[1..].iter().all(|&v| v == 0.0));
        }
    }

    #[test]
    fn full_mix_leaves_room_for_effects() {
        let stems = render_stems();
        let mix = target_mix(Mood::Playing { speed_level: 10 });
        let peak = (0..stems[0].len())
            .map(|i| {
                (0..STEMS)
                    .map(|s| stems[s][i] * mix[s] * MUSIC_VOLUME)
                    .sum::<f32>()
                    .abs()
            })
            .fold(0.0f32, f32::max);
        assert!(peak <= 0.5, "full mix peaks at {peak}");
    }

    /// Write the stems out for listening:
    /// `SFX_DUMP_DIR=/tmp/viper cargo test dump_music -- --ignored`
    #[test]
    #[ignore]
    fn dump_music() {
        let dir = std::env::var("SFX_DUMP_DIR").expect("set SFX_DUMP_DIR");
        std::fs::create_dir_all(&dir).unwrap();
        let stems = render_stems();
        let names = ["lyre", "aulos", "drum", "sistrum"];
        let mut mix = vec![0.0f32; stems[0].len()];
        for (stem, name) in stems.iter().zip(names) {
            let path = std::path::Path::new(&dir).join(format!("music-{name}.wav"));
            std::fs::write(path, crate::synth::to_wav(stem)).unwrap();
            for (m, s) in mix.iter_mut().zip(stem) {
                *m += s * 0.3;
            }
        }
        let path = std::path::Path::new(&dir).join("music-full.wav");
        std::fs::write(path, crate::synth::to_wav(&mix)).unwrap();
    }
}
