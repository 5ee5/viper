//! Sound-effect synthesis. Everything is generated at startup from code, so
//! there are no audio files. This module is pure (no macroquad), so the
//! sounds are tested headless.
//!
//! The sounds belong to a Roman courtyard: a plucked lyre for eating, a
//! sistrum shaken on speed-ups, a buccina horn for the laurel wreath, and
//! stone underfoot: taps for turns, a crack and a drum for death, and a
//! slab set down for the results.

use crate::core::food::FoodKind;

pub const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    /// A turn: a soft stone tap.
    Tap,
    /// A menu move: a lighter, higher tap.
    Tick,
    /// Eating: a lyre pluck, higher for richer finds.
    Pluck(FoodKind),
    /// The laurel wreath: a short buccina call.
    Horn,
    /// A speed-up: the sistrum's rattling discs.
    Sistrum,
    /// Death: a stone crack over a low frame drum.
    Crack,
    /// The results plaque set down.
    Slab,
    /// A run starts: a strummed lyre chord.
    Start,
    /// Every interior stone is covered: a rising arpeggio.
    Complete,
}

impl Sfx {
    pub fn all() -> Vec<Sfx> {
        let mut all = vec![
            Sfx::Tap,
            Sfx::Tick,
            Sfx::Horn,
            Sfx::Sistrum,
            Sfx::Crack,
            Sfx::Slab,
            Sfx::Start,
            Sfx::Complete,
        ];
        all.extend(FoodKind::ALL.iter().map(|&k| Sfx::Pluck(k)));
        all
    }
}

/// D Dorian, D4 up to D5: the pitch each pickup plucks, in point order.
pub const DORIAN: [f32; 8] = [
    293.66, 329.63, 349.23, 392.00, 440.00, 493.88, 523.25, 587.33,
];

pub fn pluck_pitch(kind: FoodKind) -> f32 {
    DORIAN[kind.index()]
}

/// Render one effect as mono samples at [`RATE`].
pub fn render(sfx: Sfx) -> Vec<f32> {
    match sfx {
        Sfx::Tap => {
            let mut b = buf(0.09);
            noise_burst(&mut b, 0.0, 0.018, 2_400.0, 900.0, 1.0, 11);
            thump(&mut b, 0.0, 190.0, 120.0, 0.03, 0.6);
            finish(b, 0.32)
        }
        Sfx::Tick => {
            let mut b = buf(0.06);
            noise_burst(&mut b, 0.0, 0.012, 5_000.0, 1_800.0, 1.0, 12);
            thump(&mut b, 0.0, 420.0, 300.0, 0.02, 0.5);
            finish(b, 0.25)
        }
        Sfx::Pluck(kind) => {
            let f = pluck_pitch(kind);
            let mut b = buf(1.1);
            pluck(&mut b, 0.0, f, 0.9, 0.55, 1.0, 20 + kind.index() as u32);
            // A quiet octave string rings in sympathy.
            pluck(
                &mut b,
                0.012,
                f * 2.0,
                0.5,
                0.4,
                0.3,
                40 + kind.index() as u32,
            );
            finish(b, 0.6)
        }
        Sfx::Horn => {
            let mut b = buf(0.95);
            brass(&mut b, 0.0, 293.66, 0.22, 0.8);
            brass(&mut b, 0.2, 440.0, 0.62, 1.0);
            finish(b, 0.55)
        }
        Sfx::Sistrum => {
            let mut b = buf(0.6);
            for (i, t) in [0.0, 0.12, 0.24].into_iter().enumerate() {
                metal(&mut b, t, 1.0 - i as f32 * 0.15, 60 + i as u32);
            }
            finish(b, 0.45)
        }
        Sfx::Crack => {
            let mut b = buf(1.0);
            noise_burst(&mut b, 0.0, 0.05, 7_000.0, 1_500.0, 1.0, 70);
            let mut rng = Noise::new(71);
            // Splinters: a run of sharp clicks as the crack spreads.
            for i in 0..9 {
                let t = 0.03 + i as f32 * 0.03 + rng.next().abs() * 0.02;
                noise_burst(
                    &mut b,
                    t,
                    0.006,
                    8_000.0,
                    2_500.0,
                    0.6 - i as f32 * 0.05,
                    72 + i,
                );
            }
            thump(&mut b, 0.0, 95.0, 48.0, 0.45, 1.2);
            finish(b, 0.8)
        }
        Sfx::Slab => {
            let mut b = buf(0.5);
            thump(&mut b, 0.0, 120.0, 60.0, 0.16, 1.0);
            noise_burst(&mut b, 0.0, 0.06, 900.0, 80.0, 0.7, 80);
            finish(b, 0.5)
        }
        Sfx::Start => {
            let mut b = buf(1.3);
            for (i, f) in [146.83, 220.0, 293.66, 440.0].into_iter().enumerate() {
                pluck(&mut b, i as f32 * 0.035, f, 1.0, 0.5, 0.8, 90 + i as u32);
            }
            finish(b, 0.55)
        }
        Sfx::Complete => {
            let mut b = buf(1.8);
            for (i, f) in [293.66, 349.23, 440.0, 587.33, 698.46]
                .into_iter()
                .enumerate()
            {
                pluck(&mut b, i as f32 * 0.11, f, 1.1, 0.55, 0.8, 100 + i as u32);
            }
            finish(b, 0.6)
        }
    }
}

fn buf(secs: f32) -> Vec<f32> {
    vec![0.0; (secs * RATE as f32) as usize]
}

fn index(t: f32) -> usize {
    (t * RATE as f32) as usize
}

/// A small xorshift noise source, so every sound renders the same each run.
pub(crate) struct Noise(u32);

impl Noise {
    pub(crate) fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }

    /// White noise in -1..1.
    pub(crate) fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// One-pole low-pass coefficient for a cutoff in Hz.
pub(crate) fn lp_coef(hz: f32) -> f32 {
    1.0 - (-std::f32::consts::TAU * hz / RATE as f32).exp()
}

/// A Karplus–Strong plucked string mixed into `out` from `start` seconds.
/// `decay` is the time to fall by 60 dB; `bright` (0..1) is how much of
/// the pick's noise stays unfiltered.
pub(crate) fn pluck(
    out: &mut [f32],
    start: f32,
    freq: f32,
    decay: f32,
    bright: f32,
    vol: f32,
    seed: u32,
) {
    let period = (RATE as f32 / freq).round().max(2.0) as usize;
    let mut noise = Noise::new(seed);
    let mut ring: Vec<f32> = Vec::with_capacity(period);
    let mut lp = 0.0;
    for _ in 0..period {
        let n = noise.next();
        lp += (n - lp) * (0.15 + 0.85 * bright);
        ring.push(lp);
    }
    // Loss per trip round the loop, for a 60 dB fall over `decay`.
    let g = 0.001_f32.powf(1.0 / (freq * decay));
    let from = index(start);
    let attack = index(0.002).max(1);
    // Past 1.7 × the 60 dB time the string is below -100 dB; stop there.
    let ring_out = index(decay * 1.7);
    for (i, slot) in out.iter_mut().skip(from).take(ring_out).enumerate() {
        let k = i % period;
        let y = ring[k];
        let next = ring[(k + 1) % period];
        ring[k] = (y + next) * 0.5 * g;
        let env = (i as f32 / attack as f32).min(1.0);
        *slot += y * vol * env;
    }
}

/// A pitched thump: a sine gliding from `f0` to `f1` with an exponential
/// decay, for drums and stone weight.
pub(crate) fn thump(out: &mut [f32], start: f32, f0: f32, f1: f32, decay: f32, vol: f32) {
    let from = index(start);
    let mut phase = 0.0f32;
    for (i, slot) in out.iter_mut().skip(from).enumerate() {
        let t = i as f32 / RATE as f32;
        let f = f1 + (f0 - f1) * (-t / (decay * 0.5)).exp();
        phase += std::f32::consts::TAU * f / RATE as f32;
        let env = (-t * 6.9 / decay).exp() * (t / 0.002).min(1.0);
        if t > 0.01 && env < 1e-5 {
            break;
        }
        *slot += phase.sin() * env * vol;
    }
}

/// Band-limited noise (a low-pass then a high-pass) with a fast decay.
pub(crate) fn noise_burst(
    out: &mut [f32],
    start: f32,
    decay: f32,
    lp_hz: f32,
    hp_hz: f32,
    vol: f32,
    seed: u32,
) {
    let mut noise = Noise::new(seed);
    let (a_lp, a_hp) = (lp_coef(lp_hz), lp_coef(hp_hz));
    let (mut lp, mut hp_state) = (0.0, 0.0);
    let from = index(start);
    for (i, slot) in out.iter_mut().skip(from).enumerate() {
        let t = i as f32 / RATE as f32;
        let env = (-t * 6.9 / decay).exp();
        if env < 1e-4 {
            break;
        }
        lp += (noise.next() - lp) * a_lp;
        hp_state += (lp - hp_state) * a_hp;
        *slot += (lp - hp_state) * env * vol * 2.0;
    }
}

/// A buccina: a buzzy, slightly breathy brass note held for `dur` seconds,
/// with a soft swell in and a short release.
fn brass(out: &mut [f32], start: f32, freq: f32, dur: f32, vol: f32) {
    let from = index(start);
    let len = index(dur);
    let release = index(0.06);
    let a = lp_coef(1_600.0);
    let mut lp = 0.0;
    let mut phase = 0.0f32;
    for (i, slot) in out.iter_mut().skip(from).take(len + release).enumerate() {
        let t = i as f32 / RATE as f32;
        let vibrato = 1.0 + 0.006 * (t * 5.5 * std::f32::consts::TAU).sin() * (t / 0.2).min(1.0);
        phase = (phase + freq * vibrato / RATE as f32).fract();
        let saw = phase * 2.0 - 1.0;
        lp += (saw - lp) * a;
        let swell = (t / 0.04).min(1.0);
        let tail = if i > len {
            1.0 - (i - len) as f32 / release as f32
        } else {
            1.0
        };
        *slot += lp * swell * tail * vol;
    }
}

/// One shake of a sistrum: loose metal discs, so a cluster of inharmonic
/// partials plus bright noise, all dying away fast.
pub(crate) fn metal(out: &mut [f32], start: f32, vol: f32, seed: u32) {
    const PARTIALS: [f32; 5] = [3_150.0, 4_270.0, 5_530.0, 6_810.0, 8_090.0];
    let from = index(start);
    for (p, f) in PARTIALS.iter().enumerate() {
        let decay = 0.09 + p as f32 * 0.015;
        for (i, slot) in out.iter_mut().skip(from).enumerate() {
            let t = i as f32 / RATE as f32;
            let env = (-t * 6.9 / decay).exp();
            if env < 1e-4 {
                break;
            }
            *slot += (std::f32::consts::TAU * f * t + p as f32).sin() * env * vol * 0.18;
        }
    }
    noise_burst(out, start, 0.07, 12_000.0, 4_000.0, vol * 0.5, seed);
}

/// Soft-clip, scale to `peak`, and fade the last few milliseconds so the
/// sound never ends on a click.
fn finish(mut b: Vec<f32>, peak: f32) -> Vec<f32> {
    for s in &mut b {
        *s = s.tanh();
    }
    let max = b.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if max > 0.0 {
        let k = peak / max;
        for s in &mut b {
            *s *= k;
        }
    }
    let fade = index(0.008).min(b.len());
    let n = b.len();
    for i in 0..fade {
        b[n - fade + i] *= 1.0 - (i + 1) as f32 / fade as f32;
    }
    b
}

/// Mono 16-bit PCM WAV bytes, which macroquad can load from memory.
pub fn to_wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_renders_cleanly() {
        for sfx in Sfx::all() {
            let s = render(sfx);
            assert!(!s.is_empty(), "{sfx:?} is empty");
            assert!(s.iter().all(|v| v.is_finite()), "{sfx:?} has NaN or inf");
            let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!((0.05..=1.0).contains(&peak), "{sfx:?} peak {peak}");
            let tail = s[s.len() - 32..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(tail < 0.01, "{sfx:?} ends at {tail}, it would click");
        }
    }

    #[test]
    fn plucks_rise_with_the_value_of_the_find() {
        for pair in FoodKind::ALL.windows(2) {
            assert!(pluck_pitch(pair[0]) < pluck_pitch(pair[1]));
        }
    }

    #[test]
    fn pluck_sounds_at_its_pitch() {
        // Count rising zero crossings over the steady part of an A4 pluck.
        let mut b = buf(0.5);
        pluck(&mut b, 0.0, 440.0, 1.0, 0.0, 1.0, 5);
        let part = &b[index(0.1)..index(0.4)];
        let crossings = part
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count();
        let hz = crossings as f32 / 0.3;
        assert!((hz - 440.0).abs() < 15.0, "measured {hz} Hz");
    }

    #[test]
    fn wav_round_trips_through_macroquads_decoder() {
        let samples = render(Sfx::Pluck(FoodKind::Fish));
        let bytes = to_wav(&samples);
        let mut reader = audrey::Reader::new(std::io::Cursor::new(bytes)).unwrap();
        let desc = reader.description();
        assert_eq!(desc.sample_rate(), RATE);
        assert_eq!(desc.channel_count(), 1);
        let decoded: Vec<f32> = reader.samples::<f32>().map(Result::unwrap).collect();
        assert_eq!(decoded.len(), samples.len());
        for (a, b) in decoded.iter().zip(&samples) {
            assert!((a - b).abs() < 1e-3);
        }
    }

    /// Write every effect to `$SFX_DUMP_DIR` for listening:
    /// `SFX_DUMP_DIR=/tmp/viper cargo test dump_wavs -- --ignored`
    #[test]
    #[ignore]
    fn dump_wavs() {
        let dir = std::env::var("SFX_DUMP_DIR").expect("set SFX_DUMP_DIR");
        std::fs::create_dir_all(&dir).unwrap();
        for sfx in Sfx::all() {
            let name = format!("{sfx:?}").to_lowercase().replace(['(', ')'], "-");
            let path = std::path::Path::new(&dir).join(format!("{name}.wav"));
            std::fs::write(path, to_wav(&render(sfx))).unwrap();
        }
    }
}
