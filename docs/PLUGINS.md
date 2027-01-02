# Plugins: what KL Studio can host, and where to get more

KL Studio is a Honeydew fork, so it has three plugin routes. Only the first works on Android.

## 1. Built-in plugins (every platform, Android included)

Compiled into the app from Lemon Studio (`vendor/lemon-studio`, GPL-3.0-or-later). They are always
installed and their editors draw inside the rack card. List: `src/plugins/builtin.rs` (`lemon_plugins!`).

Instruments: Lemon 3x Osc, Lemon Sampler, Citrus (6-op FM), Lemon Drum Sampler (32 pads), Lemon Slicer.
Effects: Lemon Parametric EQ 2, Lemon Soft Clipper, Lemon Fast Distortion, Lemon Balance, Lemon Stereo
Enhancer, Lemon Transient Processor, Lemon Chorus, Lemon Stereo Shaper, Lemon Filter, Lemon Flanger,
Lemon Phaser, Lemon Delay, Lemon Vocoder, Press (multiband maximiser), Pulp Filter (tempo-synced).
Controllers and tools: Lemon Peak Controller, Lemon Formula Controller, Tesla (audio editor/recorder).

### Added in KL Studio (own Rust plugins, `crates/kl-*`)

Four dynamics plugins written for KL Studio with nih-plug, linked into `libhoneydew.so` like the Lemon
ones (`src/plugins/builtin.rs`, `lemon_plugins!`). They have no editor of their own: the rack card
shows their parameters as sliders.

| Plugin | What it is | Parameters |
|---|---|---|
| KL Compressor | feed-forward, stereo-linked compressor | Threshold, Ratio, Attack, Release, Knee, Makeup, Mix |
| KL Leveler | automatic leveler, lifts only, to a target | Target, Speed, Max gain, Mix |
| KL Limiter | look-ahead brickwall limiter | Ceiling, Release, Look-ahead |
| KL Gate | noise gate with a hold time | Threshold, Range, Attack, Release, Hold |
| KL Reverb | algorithmic reverb (combs and all-passes) | Room size, Damping, Width, Pre-delay, Mix |
| KL Tape | tanh tape saturation with a tone filter | Drive, Tone, Output, Mix |
| KL Imager | stereo width and mono bass | Width, Mono bass, Mix |
| KL De-esser | split-band de-esser | Frequency, Threshold, Range, Mix |
| KL Multiband | three-band compressor | Low/High split, 3 thresholds, Ratio, Attack, Release, Mix |
| KL Crush | bitcrusher | Bits, Downsample, Mix |
| KL Tremolo | tremolo and autopan | Rate, Depth, Stereo phase, Mix |
| KL Autowah | envelope filter (state-variable band-pass) | Frequency, Depth, Resonance, Speed, Mix |
| KL Ring Mod | ring modulator | Frequency, Stereo offset, Mix |
| KL Vibrato | vibrato on a short delay line | Rate, Depth, Stereo phase, Mix |
| KL Pitch | pitch shifter (two crossfaded voices) | Pitch, Mix |
| KL Expander | downward expander (soft gate with a ratio) | Threshold, Ratio, Attack, Release, Range, Mix |
| KL Pump | pumping / trance gate (LFO ducking) | Rate, Depth, Shape, Stereo phase, Mix |
| KL Ping-Pong | ping-pong delay with a damped loop | Time, Feedback, Tone, Mix |
| KL Duck | sidechain ducker (sidechain input, or its own level) | Threshold, Depth, Attack, Release, Mix |
| KL Hall | feedback-delay-network reverb (4 lines, Householder) | Room size, Decay, Damping, Pre-delay, Mix |

To add another: make `crates/kl-<name>` with `os_plugkit::linked_clap_entry!(Type)`, add it to the
root `Cargo.toml`'s dependencies and to `lemon_plugins!` in `src/plugins/builtin.rs`.

Each KL crate also carries its factory presets: `PRESETS` (name + the parameters' values in their own
units, in declaration order) and `preset_values()`, the same presets as normalized 0..1 values in the
plugin's parameter order — what a module's `params` (after `Enable`) takes. Loading one into a module
is the card menu's picker, which is not wired yet.

### Added in KL Studio (upstream Lemon Studio, not in Honeydew 0.5.6)

| Plugin | What it is | CLAP id |
|---|---|---|
| Lemon SoundFont Player | SoundFont 2 player | org.openstudio.lemon-soundfont |
| Smith | additive synthesizer | org.openstudio.smith |

They come from Lemon Studio at the same pinned commit (`vendor/lemon-studio/plugins.txt`,
`tools/sync-lemon-plugins.sh`), are in `src/plugins/builtin.rs`, and run on every platform,
Android included.

Left out, and why:

- **Lemon Reverb** and **Lemon Limiter**: Honeydew already has its own Lemon Reverb and Lemon Limiter
  effects (`crates/audio/src/lemon.rs`), so the plugin copies would put a second "Lemon Reverb" and
  "Lemon Limiter" in the picker.
- **Lemon Drop** (visualizer): it needs upstream's floating-window API in `os-plugkit`
  (`Window::win`, `set_rect`, `monitors`…), which Honeydew's embedded-editor `os-plugkit` does not
  have. Adding it means porting that window code first.

To add another the same way:

1. add its name to `vendor/lemon-studio/plugins.txt`, run `tools/sync-lemon-plugins.sh`
2. write its Honeydew manifest (`vendor/lemon-studio/<name>/Cargo.toml`), like `lemon-delay`'s
3. add a dependency line to the root `Cargo.toml` with `features = ["linked", "embed"]`
4. add the crate to `lemon_plugins!` in `src/plugins/builtin.rs` (and its VST3 class id to `VST3_CLASSES`)
5. `cargo test` and `tools/android-dist.sh`

## 2. Desktop VST3 / VST2 / CLAP (Windows, Linux, macOS)

Honeydew's desktop build scans VST3, VST2 and CLAP plugins (`src/plugins/scan.rs`) and hosts them
through Lemon Studio's hosts. Free, open-source plugins that work well and can be shipped/used under
their own licences:

| Plugin | Type | Licence |
|---|---|---|
| [Surge XT](https://github.com/surge-synthesizer/surge) | hybrid synth (VST3, CLAP, LV2) | GPL-3.0 |
| [Vital](https://github.com/mtytel/vital) | wavetable synth | GPL-3.0 |
| [Dexed](https://github.com/asb2m10/dexed) | DX7 FM synth | GPL-3.0 |
| [sfizz](https://github.com/sfztools/sfizz) | SFZ sampler (also on Android) | BSD-2-Clause |
| [LSP Plugins](https://github.com/lsp-plugins/lsp-plugins) | EQ, compressors, reverbs | GPL-3.0 |
| [Airwindows](https://github.com/airwindows/airwindows) | many small effects | MIT |

Where Honeydew looks: `~/.vst3`, `~/.vst`, `~/.clap` (Linux), the standard folders on Windows/macOS,
plus your own folders in SETTINGS → Plugins. Windows plugins on Linux: yabridge or vstbridge.

## 3. Plugins on Android

Android has no VST format. Three routes, in order of difficulty:

1. **Built-in plugins** (section 1) — already work.
2. **VST3 bridge (HyperionElectronicsCo fork)** — compiles the VST3 host core for Android ARM64.
   A plugin must be rebuilt for Android (`Contents/aarch64-android/<name>.so`) or wrapped with their
   `linux-vst3-to-android` packager. Experimental, headless (no plugin windows).
   Source: https://github.com/HyperionElectronicsCo/honeydew (282 commits ahead of upstream)
3. **AAP (Audio Plugins for Android)** — the Android plugin standard (https://androidaudioplugin.org,
   `aap-core`, MIT). Upstream issue #70 asked for it and was closed as not planned; it is a large job.

## Organising plugin files

Keep the catalogue in one place and never commit third-party binaries to this repository:

- `docs/PLUGINS.md` (this file) — what is bundled, what can be added, licences.
- Desktop plugins: the folders Honeydew scans (above), or SETTINGS → Plugins → your own folders.
- Android: only built-ins today; the VST3 bridge (if ported) reads
  `files/plugins/vst3/<Name>.vst3/Contents/aarch64-android/<Name>.so`.

### AAP plugins on Android (KL Studio)

SETTINGS → **AAP plugins** lists the AAP (Audio Plugins for Android) plugin apps that exist, one per
row in its popup, and installs any of them with a tap: the APK comes from that project's GitHub
release (`src/aap.rs`, `PLUGINS`), then the system's installer (`android::install_apk`, the same
route in-app updates take). After installing, the row shows how many are on the phone; the list
reads them from the services that answer `org.androidaudioplugin.AudioPluginService.V4` and older
(`HoneydewActivity.aapPlugins`, the manifest's `<queries>`).

They do **not** play yet: an AAP plugin runs in its own app and a host talks to it over Binder, so
playing one needs the AAP host (a Kotlin/NDK bridge), which this build does not have. Until then
they are installed and listed, and the built-in plugins are what sound.

Check a plugin's licence before bundling it. GPL-3.0 plugins (Surge XT, Vital, Dexed, LSP) can be
bundled in a GPL app only if their source is included or offered; MIT/BSD ones need only the notice.
