//! KL Pitch: KL Studio's own pitch shifter — the signal read from a delay line at a speed other than the write's, in
//! two voices half a window apart whose triangular gains crossfade, so the pitch moves by the semitones the knob asks
//! for without a click.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The window the two voices read in, in samples at 44.1 kHz (scaled with the sample rate).
const WINDOW: f32 = 2048.0;

/// The pitch shifter's parameters.
#[derive(Params)]
pub struct KlPitchParams {
    /// The shift, in semitones.
    #[id = "pitch"]
    pub pitch: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlPitchParams {
    fn default() -> Self {
        Self {
            pitch: FloatParam::new(
                "Pitch",
                0.0,
                FloatRange::Linear {
                    min: -12.0,
                    max: 12.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(50.0))
            .with_unit(" st")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            mix: FloatParam::new(
                "Mix",
                100.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
        }
    }
}

/// The plugin.
#[derive(Default)]
pub struct KlPitch {
    params: Arc<KlPitchParams>,
    sample_rate: f32,
    /// The delay lines, per channel.
    lines: [Vec<f32>; 2],
    write: usize,
    /// The two voices' read position in the window, 0..1.
    phase: f32,
    /// The window's length in samples.
    window: f32,
    made: bool,
}

impl Plugin for KlPitch {
    const NAME: &'static str = "KL Pitch";
    const VENDOR: &'static str = "KL Studio";
    const URL: &'static str = "https://github.com/kaleedbg-cloud/KL-Studio";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(2),
        main_output_channels: NonZeroU32::new(2),
        aux_input_ports: &[],
        aux_output_ports: &[],
        names: PortNames::const_default(),
    }];

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn initialize(
        &mut self,
        _layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;
        self.window = WINDOW * (self.sample_rate / 44100.0).max(1.0);
        let len = self.window as usize * 2 + 8;
        self.lines = [vec![0.0; len], vec![0.0; len]];
        self.write = 0;
        self.phase = 0.0;
        self.made = true;
        true
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.fill(0.0);
        }
        self.write = 0;
        self.phase = 0.0;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        if !self.made {
            return ProcessStatus::Normal;
        }
        let samples = buffer.samples();
        let channels = buffer.as_slice();
        let len = self.lines[0].len();
        for i in 0..samples {
            let semitones = self.params.pitch.smoothed.next();
            let mix = self.params.mix.smoothed.next() / 100.0;
            let ratio = 2f32.powf(semitones / 12.0);

            // The read position moves faster or slower than the write: the pitch follows.
            self.phase += (1.0 - ratio) / self.window;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            if self.phase < 0.0 {
                self.phase += 1.0;
            }
            let mut other = self.phase + 0.5;
            if other >= 1.0 {
                other -= 1.0;
            }
            // The two voices' triangular gains, which sum to one.
            let gain_a = 1.0 - (2.0 * self.phase - 1.0).abs();
            let gain_b = 1.0 - (2.0 * other - 1.0).abs();
            let delay_a = self.phase * self.window;
            let delay_b = other * self.window;

            for (c, channel) in channels.iter_mut().enumerate() {
                let line = &mut self.lines[c];
                line[self.write] = channel[i];
                let read = |delay: f32| -> f32 {
                    let at = (self.write as f32 + len as f32 - delay) % len as f32;
                    let low = at.floor() as usize % len;
                    let high = (low + 1) % len;
                    let frac = at - at.floor();
                    line[low] * (1.0 - frac) + line[high] * frac
                };
                let wet = read(delay_a) * gain_a + read(delay_b) * gain_b;
                let dry = channel[i];
                channel[i] = dry + (wet - dry) * mix;
            }
            self.write = (self.write + 1) % len;
        }
        ProcessStatus::Normal
    }
}

/// A factory preset: its name, and the parameters' values in their own units, in the order the parameters are
/// declared.
pub struct Preset {
    pub name: &'static str,
    pub values: &'static [f32],
}

/// The factory presets.
pub const PRESETS: &[Preset] = &[
    Preset {
        name: "Octave up",
        values: &[12.0, 100.0],
    },
    Preset {
        name: "Octave down",
        values: &[-12.0, 100.0],
    },
    Preset {
        name: "Fifth up",
        values: &[7.0, 100.0],
    },
    Preset {
        name: "Detune",
        values: &[0.15, 50.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlPitchParams::default();
    let fields = [&p.pitch, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlPitch {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-pitch";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Pitch: pitch shifter");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::PitchShifter,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlPitch);
