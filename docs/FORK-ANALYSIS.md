# Honeydew forks: what each one adds

Surveyed on 2026-12-31 from the GitHub API (`daijro/honeydew/forks`, compared against `main`).
97 forks exist; 24 have commits ahead of upstream. The rest are unmodified or only have uploads.

| Fork | Ahead / behind | ★ | What it adds | What KL Studio should take |
|---|---|---|---|---|
| [jikk12kk-bot-bot/honeydew](https://github.com/jikk12kk-bot-bot/honeydew) | 552 / 10 | 8 | The largest feature fork: Wavetable synth, stem separation (SCNet, MIT, offline), Performance mode, MIDI Out + MIDI clock, MCP server inside the app (desktop, Android, iOS, over Wi-Fi with a token), Displayer panel + MP4 render, linked clips, comping takes, punch in/out, audio warping, pitch editing, Python note scripts, time-signature changes, Beat Gate, Frequency Shifter, Convolution Reverb, FX Chain, delay compensation | MCP control on Android, stem separation, Performance mode, linked clips |
| [HyperionElectronicsCo/honeydew](https://github.com/HyperionElectronicsCo/honeydew) | 282 / 0 | 3 | VST3/CLAP host core compiled for Android ARM64 (`Contents/aarch64-android/<name>.so`), a HUPB Native ABI v1 loader + example plugin, and a companion `linux-vst3-to-android` packager (Termux, glibc shim, dependency bundling). Headless: no plugin editors on Android yet | The Android VST3 bridge (this is the only fork that runs desktop-format plugins on a phone) |
| [junkk9/honeydew](https://github.com/junkk9/honeydew) | 236 / 3 | 0 | DewSerum (3-osc wavetable sampler synth), DewColor (resonator bank), DewFormant (vowel filter), DewGrain (granular pitch delay), DewOTT (OTT compressor), DewWarp (time-stretch/pitch), DewSperser (allpass disperser) | The synth and effects, if they build cleanly on Android |
| [jellyscoll76-Real/honeydew](https://github.com/jellyscoll76-Real/honeydew) | 228 / 5 | 1 | Rebranded "BanaForge": universal ARMv7+ARM64 APK with packaging validation, five piano-roll note styles, playlist visual/touch polish, clip envelopes | Universal APK packaging + the note-style setting |
| [gomalib/chromadew](https://github.com/gomalib/chromadew) | 11 / 0 | 0 | ChromaDew audio effect + Android APK CI | Low priority |
| [rabbit-waalker/honeydew](https://github.com/rabbit-waalker/honeydew) | 13 / 0 | 0 | Offline sound-pack installer flow | Low priority |
| [thematuuuu-netizen/Fl-mobile-clone](https://github.com/thematuuuu-netizen/Fl-mobile-clone) | 29 / 5 | 0 | CI and test fixes (font truncation expectations, clippy) | Reference when tests fail |
| [AntonZun/honeydew](https://github.com/AntonZun/honeydew) | 21 / 0 | 0 | "biohazard" instrument | Low priority |

Notes:

- Fork version numbers do not follow upstream: jikk12kk-bot-bot labels its releases `0.0.38` while upstream is `0.5.6`.
- The jikk12kk-bot-bot fork is built by merging agent branches (`arena/*`) and its releases are debug APKs, so read its code before taking any of it.
- Every fork above is GPL-3.0-or-later like upstream. Taking code from any of them keeps this repository under the same licence and requires keeping their copyright lines.

## How to port a feature from a fork

1. Add the fork as a remote and fetch only its branch: `git remote add <name> https://github.com/<owner>/honeydew.git && git fetch <name> main`.
2. Inspect the diff: `git log --oneline main..<name>/main`, `git diff main..<name>/main -- <paths>`.
3. Cherry-pick the commits for the feature, or copy the files it adds, and keep the original author in the commit message.
4. Build and run the tests (see `docs/ROADMAP.md` for the checks), then commit with a note naming the fork and commit it came from.
