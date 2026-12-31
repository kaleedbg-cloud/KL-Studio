# KL Studio roadmap

Goal: a pro-level Android music studio (Android 13+, minSdk 33) with desktop-grade features, built on
the Honeydew fork and the best parts of its forks. Everything stays GPL-3.0-or-later.

## Done in this fork (2026-12-31)

- Rebranded to **KL Studio**: app name, `com.kaleed.klstudio` app id and package, JNI symbols, iOS bundle id.
- Android `minSdk` 33 (Android 13+), targetSdk 36.
- Update check and manual links point at this repository; the CC0 sound library still downloads from
  Honeydew's `sounds-0.1.4` release until this repository publishes its own.
- Docs: `docs/FORK-ANALYSIS.md`, `docs/PLUGINS.md`, `docs/SAMPLES.md`.

## Next

| # | Feature | Source | Size |
|---|---|---|---|
| 1 | ~~Add the unbundled Lemon Studio plugins~~ — done: Lemon SoundFont Player, Smith. Not taken: Lemon Reverb/Lemon Limiter (Honeydew has its own), Lemon Drop (needs os-plugkit's floating-window API) | upstream Lemon Studio | done |
| 2 | Android MIDI input (AMidi over JNI; `midir` is desktop-only) | new | medium |
| 3 | MCP control on Android (enable the control bridge on mobile, token in app settings, Wi-Fi option) | jikk12kk-bot-bot fork | medium |
| 4 | Stem separation, offline (SCNet model, ~20 MB, MIT) | jikk12kk-bot-bot fork | medium |
| 5 | Performance mode, linked clips, comping takes, punch in/out | jikk12kk-bot-bot fork | medium |
| 6 | Wavetable synth + DewSerum effects | jikk12kk-bot-bot, junkk9 forks | medium |
| 7 | Android VST3 bridge (VST3 host core for arm64, plugin folder `files/plugins/vst3`) | HyperionElectronicsCo fork | large |
| 8 | Universal ARMv7 + ARM64 APK with packaging checks | jellyscoll76-Real fork | small |
| 9 | Myanmar UI language (string table, Noto Sans Myanmar font, egui 0.35+ for harfrust shaping) | new | large |
| 10 | Fix open upstream bugs: #270 landscape, #273 files on Android, #244 rename in landscape | upstream issues | small |

## How to check a change

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace --target wasm32-unknown-unknown
```

Android (needs Java 21, Android SDK 36, NDK 28.0.13004108, cargo-ndk 4.1.2, `ANDROID_HOME`):

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi
cargo install cargo-ndk --version 4.1.2 --locked
tools/android-dist.sh --base          # APK without the sound library (downloads it in the app)
tools/android-dist.sh                 # full APK (needs the sounds/ parts)
```

These match `.github/workflows/ci.yml`; a change is ready when CI is green.
