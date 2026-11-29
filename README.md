# Viper

A Snake game in Rust with [macroquad](https://macroquad.rs), laid as a Roman floor
mosaic. It's a rewrite of the earlier ncurses C++ version (`../Viper`) with a real
window, GPU-drawn graphics and tighter controls.

## Features

- The look: every cell is a marble stone set in grout, and the snake is a slate and
  ochre mosaic serpent. The board's border is a brick meander that the serpent
  slips under to wrap. See [`docs/DESIGN.md`](docs/DESIGN.md).
- A 50×22 board whose outer frame band wraps you to the far side. Food only appears
  inside the frame.
- Eight pickups, each its own shape: egg, fig, grapes, pomegranate, fish, amphora,
  gold aureus and laurel wreath, worth 1 to 15 points. Five lie on the floor at
  once, each rolled with the same odds as the C++ foods.
- Easy, Normal and Hard start at 150, 120 and 95 ms per step. Every 8 points takes
  4 ms off, down to 55 ms. The speed level from 1 to 10 uses the C++ formula.
- Pause, play again in the same mode, and a best score that survives restarts.
- On launch, the title is laid tile by tile. Eating knocks chips out of the floor,
  and death cracks it. Results are carved on a stone plaque.
- Sound effects are synthesized in code, with no audio files. Eating plucks a lyre,
  pitched higher for richer finds on a D Dorian scale. Turns tap the stone, a
  speed-up shakes a sistrum, and a laurel wreath gets a buccina call. Death cracks
  the floor over a frame drum, and the results plaque thuds down.
- Music, also synthesized: an original dance in D Dorian for lyre, aulos, frame
  drum and sistrum. It starts on the lyre alone. The aulos tune joins at speed II,
  the drum at IV and the sistrum at VII. It drops back to the lyre when paused or
  after a run. Each 24-second loop ends on a breath, and the loop point sits inside
  that rest, so macroquad's looping glitch falls on silence.
- Reduced motion, a switch on the menu, turns off the shake, slides and the title
  animation. It is saved with the best score. `VIPER_REDUCED_MOTION=1` turns it on
  at launch whatever was saved. On Android it starts on when the system's "Remove
  animations" is on.
- Resizable window.

### Changes from the C++ version

- Pressing a key no longer makes the snake step early. Movement runs on its own clock.
- Turns pressed faster than the snake moves wait in a two-turn queue. Each turn is
  checked against the one before it, so a quick Up-then-Left can't fold the snake
  back onto its neck.
- Five pickups are down at once instead of one, so a big board isn't mostly empty
  travel. Each eaten pickup is replaced straight away.
- P or Esc pauses. Q quits from the menu, the pause screen and the results.
- Death holds for a moment so you can see what happened.
- R plays again in the same mode instead of going back to the menu, and the menu
  remembers the last mode.
- Placing food can't hang when the floor is full. Filling it ends the run as
  "Floor complete".
- The best score moved out of the current directory (see below).

## Build and run

```bash
cargo run --release
```

On Linux you need the OpenGL, X11 and ALSA development libraries (Wayland works as
a fallback). Text uses Domitian, an OFL Palatino that is built into the game (see
[`assets/fonts/README.md`](assets/fonts/README.md)).

To put Viper in your Linux program list, run `./linux/install.sh`. It builds the
game into `~/.local/bin/viper` and adds its icon and a menu entry for your user, no
root needed. Run it again after pulling to update, or with `--uninstall` to remove
it. Your best score stays either way.

## Android

Viper builds into an APK with [cargo-quad-apk](https://github.com/not-fl3/cargo-quad-apk).
The settings are in `[package.metadata.android]` in `Cargo.toml`: the package is
`rust.viper`, it targets Android SDK 31, runs fullscreen in portrait, and builds
for 32- and 64-bit ARM. Build it in Docker, which has the SDK and NDK:

```bash
./android/build-apk.sh
```

The script builds `android/Dockerfile` first. That file is the `notfl3/cargo-apk`
image with current Rust and cargo-quad-apk from its GitHub master, because the
image's own Rust 1.79 and cargo-quad-apk 0.1.4 can't build Viper. The first run
downloads the image (several GB) and compiles everything; later runs are quick.
The script also keeps the debug signing key in `~/.config/viper-android` (set
`VIPER_ANDROID_KEYS` to move it) and gives the build files back to your user.

The APK lands in `target/android-artifacts/release/apk/`. With USB debugging on,
install or update it and read its log:

```bash
adb install -r target/android-artifacts/release/apk/viper.apk
adb logcat --pid=$(adb shell pidof -s rust.viper)
```

### Signing

By default the APK is signed with the debug key the script keeps. That's fine for
your own phone but not for sharing or Google Play. To sign with your own key, make
a keystore once and keep it safe:

```bash
keytool -v -genkey -keystore viper.keystore -alias viper -keyalg RSA -validity 10000
```

Then build unsigned and sign it. `zipalign` and `apksigner` come with the Android
build tools, and are also in the image under `/opt/android-sdk-linux/build-tools/`.

```bash
./android/build-apk.sh --nosign
zipalign -f -p 4 target/android-artifacts/release/apk/viper.apk viper-aligned.apk
apksigner sign --ks viper.keystore --ks-key-alias viper viper-aligned.apk
apksigner verify viper-aligned.apk
```

Android only installs an update over an app signed with the same key. Sign every
release with the same keystore, and raise `version_code` in `Cargo.toml` each
time. If the key is lost, players have to uninstall (which deletes their best
score) to install a build signed with a new one. The same goes for switching
between the debug key and your own.

## Controls

| Key | Action |
| --- | --- |
| Arrows or WASD | Turn |
| Enter or Space | Start from the menu, or switch reduced motion |
| P or Esc | Pause and carry on |
| R | Play again after a run |
| Enter or Esc | Back to the menu after a run |
| Q | Quit (menu, pause, results) |
| M | Sound on and off |
| N | Music on and off |

On a phone, held upright, the board is drawn a quarter turn round so it stands
22 wide and 50 tall. It is the same board and the same game; swipes follow the
screen.

| Touch | Action |
| --- | --- |
| Swipe | Turn. Keep dragging to chain turns, e.g. right then up in one stroke |
| Swipe up or down, tap | Choose and start from the menu |
| Pause button (top right) | Pause and carry on |
| Tap | Carry on from the pause screen |
| Play again, Menu | The buttons on the results plaque |
| Back | Like Esc: pause, or back to the menu after a run |

## Best score and settings

The best score is stored as a plain number in `$XDG_DATA_HOME/viper/highscore`, or
`~/.local/share/viper/highscore` when that isn't set. Writes are atomic, and a damaged
file is moved to `highscore.bad` rather than overwritten. Settings sit next to it in
`settings`, one `key=value` a line. On Android both live in the app's internal
storage.

## Project layout

- `src/core/`: game logic with no window code, all unit tested.
  - `grid.rs`: positions, directions, wrapping.
  - `food.rs`: the eight pickups, the weighted roll and placement.
  - `game.rs`: stepping, the turn queue, eating, speed, death, stats and events.
  - `rng.rs`: a small seeded xorshift generator.
- `src/save.rs`: best-score and settings paths, load and atomic save (tested).
- `src/platform.rs`: the one file that checks for Android: the data folder, touch,
  screen density and the reduced motion default.
- `src/input/`: keyboard (`keyboard.rs`) and touch (`touch.rs`, pure and tested)
  merged into core input in `mod.rs`.
- `src/render.rs`: all drawing, laid out from the window size each frame: the
  panel, serpent, strip, menu and results plaque.
- `src/pickups.rs`: the eight pickup drawings.
- `src/fx.rs`: event-driven effects (chips, popups, crack, shake, speed flash).
- `src/synth.rs`: sound-effect synthesis and WAV encoding (pure, tested). To listen
  to every effect: `SFX_DUMP_DIR=/tmp/viper cargo test dump_wavs -- --ignored`.
- `src/music.rs`: the music stems, their loop seam and the mix for each mood
  (pure, tested). `SFX_DUMP_DIR=/tmp/viper cargo test dump_music -- --ignored`
  writes the stems and a full mix.
- `src/audio.rs`: plays sounds in answer to game events and fades the music stems;
  the only audio user.
- `src/main.rs`: window, screen flow and wiring.
- `assets/fonts/`: the bundled Domitian font and its license.
- `linux/`: the menu entry (`viper.desktop`) and `install.sh`.
- `android/`: the launcher icon (`icon.svg`, rendered into `res/`), the build
  image (`Dockerfile`) and `build-apk.sh`.
- `docs/DESIGN.md`: the visual design: tokens, type, layout and principles.

Run the tests with `cargo test`.

## License

MIT, see `LICENSE`.
