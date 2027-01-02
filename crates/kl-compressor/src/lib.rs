//! KL Compressor: KL Studio's own dynamics compressor, built into the app (linked into `libhoneydew.so`, no exported
//! symbols: `os_plugkit::linked_clap_entry!` gives the entry table `src/plugins/builtin.rs` hosts).
//!
//! Feed-forward, stereo-linked: a peak detector over both channels, a soft knee, the gain reduction smoothed in dB
//! with separate attack and release times, then makeup gain and a dry/wet mix.

use std::num::NonZeroU32;
use std::sync::Arc;

use nih_plug::prelude::*;

/// The compressor's parameters.
#[derive(Params)]
pub struct KlCompressorParams {
    /// Level the reduction starts at, in dB.
    #[id = "thresh"]
    pub threshold: FloatParam,
    /// How much the level over the threshold is reduced, 4:1 by default.
    #[id = "ratio"]
    pub ratio: FloatParam,
    /// Time the reduction takes to reach a new, louder level.
    #[id = "attack"]
    pub attack: FloatParam,
    /// Time it takes to let go.
    #[id = "rel"]
    pub release: FloatParam,
    /// Width of the soft knee, in dB (0: a hard knee).
    #[id = "knee"]
    pub knee: FloatParam,
    /// Gain added after the reduction, in dB.
    #[id = "makeup"]
    pub makeup: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlCompressorParams {
    fn default() -> Self {
        Self {
            threshold: FloatParam::new(
                "Threshold",
                -18.0,
                FloatRange::Linear {
                    min: -60.0,
                    max: 0.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            ratio: FloatParam::new(
                "Ratio",
                4.0,
                FloatRange::Linear {
                    min: 1.0,
                    max: 20.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_value_to_string(Arc::new(|v| format!("{v:.1}:1"))),
            attack: FloatParam::new(
                "Attack",
                10.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 100.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            release: FloatParam::new(
                "Release",
                120.0,
                FloatRange::Skewed {
                    min: 5.0,
                    max: 2000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            knee: FloatParam::new(
                "Knee",
                6.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 18.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            makeup: FloatParam::new(
                "Makeup",
                0.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 24.0,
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
pub struct KlCompressor {
    params: Arc<KlCompressorParams>,
    sample_rate: f32,
    /// The gain reduction in dB (positive), the smoothed detector.
    reduction_db: f32,
}

impl Plugin for KlCompressor {
    const NAME: &'static str = "KL Compressor";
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
        self.reduction_db = 0.0;
        true
    }

    fn reset(&mut self) {
        self.reduction_db = 0.0;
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
            let threshold = self.params.threshold.smoothed.next();
            let ratio = self.params.ratio.smoothed.next().max(1.0);
            let attack = self.params.attack.smoothed.next().max(0.01);
            let release = self.params.release.smoothed.next().max(0.01);
            let knee = self.params.knee.smoothed.next().max(0.0);
            let makeup = self.params.makeup.smoothed.next();
            let mix = self.params.mix.smoothed.next() / 100.0;

            // A peak detector over every channel, so the stereo image stays put.
            let mut peak = 0.0f32;
            for channel in channels.iter() {
                peak = peak.max(channel[i].abs());
            }
            let level_db = 20.0 * peak.max(1e-9).log10();
            let over = level_db - threshold;
            let slope = 1.0 - 1.0 / ratio;
            let target = if over <= -knee * 0.5 {
                0.0
            } else if over >= knee * 0.5 {
                over * slope
            } else {
                // The soft knee's quadratic curve.
                slope * (over + knee * 0.5).powi(2) / knee.max(1e-6)
            };
            // The reduction is smoothed in dB, with the attack while it grows and the release while it falls.
            let ms = match target > self.reduction_db {
                true => attack,
                false => release,
            };
            let coef = (-1.0 / (ms * 0.001 * rate)).exp();
            self.reduction_db = target + (self.reduction_db - target) * coef;

            let gain = 10f32.powf((makeup - self.reduction_db) / 20.0);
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
        name: "Vocal",
        values: &[-22.0, 3.0, 8.0, 120.0, 6.0, 4.0, 100.0],
    },
    Preset {
        name: "Drum bus",
        values: &[-16.0, 4.0, 15.0, 80.0, 3.0, 3.0, 100.0],
    },
    Preset {
        name: "Bass glue",
        values: &[-20.0, 2.5, 20.0, 150.0, 6.0, 2.0, 100.0],
    },
    Preset {
        name: "Limiting",
        values: &[-6.0, 20.0, 0.5, 50.0, 0.0, 0.0, 100.0],
    },
    Preset {
        name: "Parallel punch",
        values: &[-24.0, 6.0, 5.0, 90.0, 6.0, 8.0, 60.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlCompressorParams::default();
    let fields = [
        &p.threshold,
        &p.ratio,
        &p.attack,
        &p.release,
        &p.knee,
        &p.makeup,
        &p.mix,
    ];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlCompressor {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-compressor";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Compressor: dynamics compressor");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Compressor,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlCompressor);
