# Drum samples and the sound library

## What the app already has

- **Built-in drum kits**: four synthetic kits (`src/content/kits.rs`, `honeydew_audio::builtin_drums`),
  so Drums channels make sound before anything is downloaded.
- **The sound library** (about 740 MB, CC0 and other free sources): drum kits, sampled instruments,
  SoundFonts, presets and the demo songs. It is built from `content/sources.json` (58 sources with
  their licence) through the recipes in `content/recipes/`, and split into
  `sounds/honeydew-sounds.zip.000…` parts.
- **Your own samples**: the user folder `Documents/KL Studio/My Samples` (Android:
  the app's Honeydew-style folder in Files). The sample picker's `My Files` lists every folder in it.
  Put samples in by hand, by SONGS → Import, or Import folder.

This repository does not commit the 1.4 GB of sound parts. Build the base APK
(`tools/android-dist.sh --base`): the app downloads the library on first use from Honeydew's
`sounds-0.1.4` release (still CC0, still checked by SHA-256). To rebuild the parts from the raw
sources: `tools/release-content.sh <version>` (needs `../content-sources`, see the README).

## CC0 drum and percussion sources (from content/sources.json)

| Source | What | Licence |
|---|---|---|
| [karoryfer.big-rusty-drums](https://github.com/sfzinstruments/karoryfer.big-rusty-drums) | acoustic drum kit | CC0-1.0 |
| [karoryfer.swirly-drums](https://github.com/sfzinstruments/karoryfer.swirly-drums) | drum kit | CC0-1.0 |
| [karoryfer.unruly-drums](https://github.com/sfzinstruments/karoryfer.unruly-drums) | drum kit | CC0-1.0 |
| [virtuosity_drums](https://github.com/sfzinstruments/virtuosity_drums) | acoustic drum kit | CC0-1.0 |
| [karoryfer.frankensnare](https://github.com/sfzinstruments/karoryfer.frankensnare) | snare | CC0-1.0 |
| [Karoryfer.TheHatWithThePhat](https://github.com/sfzinstruments/Karoryfer.TheHatWithThePhat) | hi-hats | CC0-1.0 |
| [body_percussion](https://github.com/sfzinstruments/body_percussion) | body percussion | CC0-1.0 |
| [VCSL](https://github.com/sgossner/VCSL) | Versilian Community Sample Library (percussion, kits) | CC0-1.0 |
| [VSCO-2-CE](https://github.com/sgossner/VSCO-2-CE) | orchestral percussion | CC0-1.0 |
| [Kenney audio packs](https://kenney.nl/assets) | impact, UI and 8-bit SFX | CC0-1.0 |
| [Adventure Kid Waveforms](https://github.com/KristofferKarlAxelEkstrand/AKWF-FREE) | wavetables | CC0-1.0 |
| Honeydew procedural sounds | synthesized drums, clicks | CC0-1.0 |

These repos are large (0.6–1.2 GB each), so fetch them outside the repository:

```sh
git clone --depth 1 https://github.com/sfzinstruments/virtuosity_drums ~/kl-samples/virtuosity_drums
```

Then copy the WAV one-shots you want into `Documents/KL Studio/My Samples/Drums/` (a folder per kit)
and pick them in the app. Keep the source's `LICENSE`/README beside them.

## Adding a kit to the built-in library

1. Add the source to `content/sources.json` (folder, title, page, author, spdx, archives with sha256).
2. Write a recipe in `content/recipes/kits/<name>.toml` (see `content/recipes/README.md`).
3. `cargo test --manifest-path tools/content-build/Cargo.toml` and `tools/release-content.sh <new version>`.

Only CC0 (or equivalently free) sources go in; anything else needs its licence recorded and checked.
