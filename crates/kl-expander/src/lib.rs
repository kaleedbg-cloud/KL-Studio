//! KL Expander: KL Studio's own downward expander — a soft gate with a ratio: below the threshold the level is pushed
//! down by (threshold - level) x (ratio - 1), so quiet parts fade away smoothly instead of switching off.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The expander's parameters.
#[derive(Params)]
pub struct KlExpanderParams {
    /// The level the expansion starts at, in dB.
    #[id = "thresh"]
    pub threshold: FloatParam,
    /// How much the level below the threshold is pushed down, as a ratio.
    #[id = "ratio"]
    pub ratio: FloatParam,
    /// How fast the gain falls, in milliseconds.
    #[id = "attack"]
    pub attack: FloatParam,
    /// How fast it comes back, in milliseconds.
    #[id = "rel"]
    pub release: FloatParam,
    /// The most it takes off, in dB.
    #[id = "range"]
    pub range: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlExpanderParams {
    fn default() -> Self {
        Self {
            threshold: FloatParam::new(
                "Threshold",
                -40.0,
                FloatRange::Linear {
                    min: -80.0,
                    max: 0.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            ratio: FloatParam::new(
                "Ratio",
                2.0,
                FloatRange::Linear {
                    min: 1.0,
                    max: 10.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_value_to_string(Arc::new(|v| format!("{v:.1}:1"))),
            attack: FloatParam::new(
                "Attack",
                5.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 200.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            release: FloatParam::new(
                "Release",
                150.0,
                FloatRange::Skewed {
                    min: 5.0,
                    max: 2000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            range: FloatParam::new(
                "Range",
                40.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 80.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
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
pub struct KlExpander {
    params: Arc<KlExpanderParams>,
    sample_rate: f32,
    /// The reduction in dB (positive), smoothed.
    reduction_db: f32,
}

impl Plugin for KlExpander {
    const NAME: &'static str = "KL Expander";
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
            let attack = self.params.attack.smoothed.next().max(0.05);
            let release = self.params.release.smoothed.next().max(0.5);
            let range = self.params.range.smoothed.next().max(0.0);
            let mix = self.params.mix.smoothed.next() / 100.0;

            let mut peak = 0.0f32;
            for channel in channels.iter() {
                peak = peak.max(channel[i].abs());
            }
            let level_db = 20.0 * peak.max(1e-9).log10();
            // Below the threshold, every dB down goes `ratio` dB further down, never past `range`.
            let target = ((threshold - level_db) * (ratio - 1.0)).clamp(0.0, range);
            let ms = match target > self.reduction_db {
                true => attack,
                false => release,
            };
            let coef = (-1.0 / (ms * 0.001 * rate)).exp();
            self.reduction_db = target + (self.reduction_db - target) * coef;

            let gain = 10f32.powf(-self.reduction_db / 20.0);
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
        name: "Vocal clean-up",
        values: &[-45.0, 2.0, 5.0, 120.0, 30.0, 100.0],
    },
    Preset {
        name: "Drum room",
        values: &[-30.0, 3.0, 2.0, 80.0, 40.0, 100.0],
    },
    Preset {
        name: "Tight gate",
        values: &[-35.0, 8.0, 1.0, 60.0, 60.0, 100.0],
    },
    Preset {
        name: "Gentle",
        values: &[-55.0, 1.5, 20.0, 300.0, 12.0, 100.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlExpanderParams::default();
    let fields = [
        &p.threshold,
        &p.ratio,
        &p.attack,
        &p.release,
        &p.range,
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

impl ClapPlugin for KlExpander {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-expander";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Expander: downward expander");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Expander,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlExpander);
