//! KL Leveler: KL Studio's own automatic leveler — a vocal or a drum bus kept at a target level by a slow, smooth
//! gain that only ever lifts (up to a limit), so the level stays even without the pumping of a compressor.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The leveler's parameters.
#[derive(Params)]
pub struct KlLevelerParams {
    /// The level it holds the sound at, in dB.
    #[id = "target"]
    pub target: FloatParam,
    /// How fast the gain follows the level, in milliseconds.
    #[id = "speed"]
    pub speed: FloatParam,
    /// The most gain it adds, in dB.
    #[id = "maxgn"]
    pub max_gain: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlLevelerParams {
    fn default() -> Self {
        Self {
            target: FloatParam::new(
                "Target",
                -18.0,
                FloatRange::Linear {
                    min: -36.0,
                    max: 0.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            speed: FloatParam::new(
                "Speed",
                60.0,
                FloatRange::Skewed {
                    min: 1.0,
                    max: 500.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            max_gain: FloatParam::new(
                "Max gain",
                18.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 36.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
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
pub struct KlLeveler {
    params: Arc<KlLevelerParams>,
    sample_rate: f32,
    /// The mean square of the level, smoothed.
    mean_square: f32,
    /// The gain in dB, smoothed.
    gain_db: f32,
}

impl Plugin for KlLeveler {
    const NAME: &'static str = "KL Leveler";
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
        self.mean_square = 0.0;
        self.gain_db = 0.0;
        true
    }

    fn reset(&mut self) {
        self.mean_square = 0.0;
        self.gain_db = 0.0;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let samples = buffer.samples();
        let channels = buffer.as_slice();
        let rate = self.sample_rate.max(1.0);
        for i in 0..samples {
            let target = self.params.target.smoothed.next();
            let speed = self.params.speed.smoothed.next().max(0.5);
            let max_gain = self.params.max_gain.smoothed.next().max(0.0);
            let mix = self.params.mix.smoothed.next() / 100.0;

            // The level over both channels: the mean square of a short window, smoothed.
            let mut square = 0.0f32;
            for channel in channels.iter() {
                let sample = channel[i];
                square += sample * sample;
            }
            square /= channels.len().max(1) as f32;
            let window = (-1.0 / (speed * 0.001 * rate)).exp();
            self.mean_square = square + (self.mean_square - square) * window;

            // The gain that brings that level to the target, never negative and never over the limit.
            let level_db = 10.0 * self.mean_square.max(1e-12).log10();
            let wanted = (target - level_db).clamp(0.0, max_gain);
            // The gain itself follows at the same speed, so a quiet passage is not jumped on.
            self.gain_db = wanted + (self.gain_db - wanted) * window;

            let gain = 10f32.powf(self.gain_db / 20.0);
            for channel in channels.iter_mut() {
                let dry = channel[i];
                channel[i] = dry + (dry * gain - dry) * mix;
            }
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
        name: "Vocal ride",
        values: &[-18.0, 80.0, 12.0, 100.0],
    },
    Preset {
        name: "Drum bus",
        values: &[-16.0, 40.0, 10.0, 100.0],
    },
    Preset {
        name: "Gentle",
        values: &[-20.0, 200.0, 6.0, 100.0],
    },
    Preset {
        name: "Podcast",
        values: &[-16.0, 120.0, 18.0, 100.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlLevelerParams::default();
    let fields = [&p.target, &p.speed, &p.max_gain, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlLeveler {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-leveler";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Leveler: automatic leveler");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Compressor,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlLeveler);
