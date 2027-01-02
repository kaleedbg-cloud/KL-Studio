//! KL Multiband: KL Studio's own three-band compressor for a master or a bus — the signal is split at two
//! crossovers (a one-pole low-pass and the difference after it, twice), each band has its own threshold and shares
//! the ratio, attack and release, and the three are summed again.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The multiband's parameters.
#[derive(Params)]
pub struct KlMultibandParams {
    /// The low band's top, in Hz.
    #[id = "xlow"]
    pub x_low: FloatParam,
    /// The high band's bottom, in Hz.
    #[id = "xhigh"]
    pub x_high: FloatParam,
    /// The low band's threshold, in dB.
    #[id = "tlow"]
    pub t_low: FloatParam,
    /// The mid band's threshold, in dB.
    #[id = "tmid"]
    pub t_mid: FloatParam,
    /// The high band's threshold, in dB.
    #[id = "thigh"]
    pub t_high: FloatParam,
    /// The ratio every band shares.
    #[id = "ratio"]
    pub ratio: FloatParam,
    /// The attack every band shares, in milliseconds.
    #[id = "attack"]
    pub attack: FloatParam,
    /// The release every band shares, in milliseconds.
    #[id = "rel"]
    pub release: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlMultibandParams {
    fn default() -> Self {
        let freq = |name: &'static str, default: f32, min: f32, max: f32| {
            FloatParam::new(
                name,
                default,
                FloatRange::Skewed {
                    min,
                    max,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(0))
        };
        let level = |name: &'static str, default: f32| {
            FloatParam::new(
                name,
                default,
                FloatRange::Linear {
                    min: -48.0,
                    max: 0.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1))
        };
        Self {
            x_low: freq("Low split", 250.0, 80.0, 800.0),
            x_high: freq("High split", 3000.0, 1200.0, 8000.0),
            t_low: level("Low threshold", -18.0),
            t_mid: level("Mid threshold", -18.0),
            t_high: level("High threshold", -18.0),
            ratio: FloatParam::new(
                "Ratio",
                3.0,
                FloatRange::Linear {
                    min: 1.0,
                    max: 12.0,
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
pub struct KlMultiband {
    params: Arc<KlMultibandParams>,
    sample_rate: f32,
    /// The low-pass states of the two splits, per channel: the first split's, and the second's on the rest.
    low1: [f32; 2],
    low2: [f32; 2],
    /// Each band's reduction in dB (positive), smoothed.
    reduction: [f32; 3],
}

impl Plugin for KlMultiband {
    const NAME: &'static str = "KL Multiband";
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
        self.low1 = [0.0; 2];
        self.low2 = [0.0; 2];
        self.reduction = [0.0; 3];
        true
    }

    fn reset(&mut self) {
        self.low1 = [0.0; 2];
        self.low2 = [0.0; 2];
        self.reduction = [0.0; 3];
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
            let x_low = self.params.x_low.smoothed.next().max(20.0);
            let x_high = self.params.x_high.smoothed.next().max(x_low + 100.0);
            let thresholds = [
                self.params.t_low.smoothed.next(),
                self.params.t_mid.smoothed.next(),
                self.params.t_high.smoothed.next(),
            ];
            let ratio = self.params.ratio.smoothed.next().max(1.0);
            let attack = self.params.attack.smoothed.next().max(0.05);
            let release = self.params.release.smoothed.next().max(1.0);
            let mix = self.params.mix.smoothed.next() / 100.0;

            let coef_low = (-2.0 * std::f32::consts::PI * x_low / rate).exp();
            let coef_high = (-2.0 * std::f32::consts::PI * x_high / rate).exp();

            let mut bands = [[0.0f32; 2]; 3];
            for (c, channel) in channels.iter().enumerate() {
                let x = channel[i];
                let low = x + (self.low1[c] - x) * coef_low;
                self.low1[c] = low;
                let rest = x - low;
                let mid = rest + (self.low2[c] - rest) * coef_high;
                self.low2[c] = mid;
                let high = rest - mid;
                bands[0][c] = low;
                bands[1][c] = mid;
                bands[2][c] = high;
            }

            let slope = 1.0 - 1.0 / ratio;
            for (b, band) in bands.iter_mut().enumerate() {
                let peak = band[0].abs().max(band[1].abs());
                let level_db = 20.0 * peak.max(1e-9).log10();
                let target = ((level_db - thresholds[b]) * slope).max(0.0);
                let ms = match target > self.reduction[b] {
                    true => attack,
                    false => release,
                };
                let coef = (-1.0 / (ms * 0.001 * rate)).exp();
                self.reduction[b] = target + (self.reduction[b] - target) * coef;
                let gain = 10f32.powf(-self.reduction[b] / 20.0);
                band[0] *= gain;
                band[1] *= gain;
            }

            for (c, channel) in channels.iter_mut().enumerate() {
                let wet = bands[0][c] + bands[1][c] + bands[2][c];
                let dry = channel[i];
                channel[i] = dry + (wet - dry) * mix;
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
        name: "Master glue",
        values: &[250.0, 3000.0, -18.0, -18.0, -18.0, 2.5, 20.0, 200.0, 100.0],
    },
    Preset {
        name: "Bass control",
        values: &[180.0, 4000.0, -22.0, -14.0, -14.0, 4.0, 15.0, 150.0, 100.0],
    },
    Preset {
        name: "De-harsh",
        values: &[250.0, 3000.0, -14.0, -16.0, -26.0, 4.0, 5.0, 100.0, 100.0],
    },
    Preset {
        name: "Drum bus",
        values: &[120.0, 2500.0, -16.0, -16.0, -16.0, 3.0, 10.0, 80.0, 100.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlMultibandParams::default();
    let fields = [
        &p.x_low, &p.x_high, &p.t_low, &p.t_mid, &p.t_high, &p.ratio, &p.attack, &p.release, &p.mix,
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

impl ClapPlugin for KlMultiband {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-multiband";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Multiband: three-band compressor");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Compressor,
        ClapFeature::Mastering,
    ];
}

os_plugkit::linked_clap_entry!(KlMultiband);
