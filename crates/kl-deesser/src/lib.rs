//! KL De-esser: KL Studio's own de-esser — the signal is split at the frequency, the high half's level sets a gain
//! reduction that only touches that high half, so the "s" and "sh" come down and the rest of the voice stays put.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The de-esser's parameters.
#[derive(Params)]
pub struct KlDeesserParams {
    /// Where the high half starts, in Hz.
    #[id = "freq"]
    pub freq: FloatParam,
    /// The level of the high half the reduction starts at, in dB.
    #[id = "thresh"]
    pub threshold: FloatParam,
    /// The most it takes off, in dB.
    #[id = "range"]
    pub range: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlDeesserParams {
    fn default() -> Self {
        Self {
            freq: FloatParam::new(
                "Frequency",
                6000.0,
                FloatRange::Skewed {
                    min: 1500.0,
                    max: 12000.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            threshold: FloatParam::new(
                "Threshold",
                -28.0,
                FloatRange::Linear {
                    min: -60.0,
                    max: 0.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            range: FloatParam::new(
                "Range",
                8.0,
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
pub struct KlDeesser {
    params: Arc<KlDeesserParams>,
    sample_rate: f32,
    /// The low half's state, per channel.
    low: [f32; 2],
    /// The reduction in dB (positive), smoothed.
    reduction_db: f32,
}

impl Plugin for KlDeesser {
    const NAME: &'static str = "KL De-esser";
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
        self.low = [0.0; 2];
        self.reduction_db = 0.0;
        true
    }

    fn reset(&mut self) {
        self.low = [0.0; 2];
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
            let freq = self.params.freq.smoothed.next().max(100.0);
            let threshold = self.params.threshold.smoothed.next();
            let range = self.params.range.smoothed.next().max(0.0);
            let mix = self.params.mix.smoothed.next() / 100.0;

            // A one-pole split: everything below `freq` is the low half, the rest the high half.
            let coef = (-2.0 * std::f32::consts::PI * freq / rate).exp();
            let mut high = [0.0f32; 2];
            let mut peak = 0.0f32;
            for (c, channel) in channels.iter().enumerate() {
                let x = channel[i];
                let low = x + (self.low[c] - x) * coef;
                self.low[c] = low;
                high[c] = x - low;
                peak = peak.max(high[c].abs());
            }
            let level_db = 20.0 * peak.max(1e-9).log10();
            let target = (level_db - threshold).clamp(0.0, range);
            // Fast down, slow back up.
            let ms = match target > self.reduction_db {
                true => 1.0,
                false => 60.0,
            };
            let smooth = (-1.0 / (ms * 0.001 * rate)).exp();
            self.reduction_db = target + (self.reduction_db - target) * smooth;
            let gain = 10f32.powf(-self.reduction_db / 20.0);

            for (c, channel) in channels.iter_mut().enumerate() {
                let dry = channel[i];
                let wet = dry - high[c] + high[c] * gain;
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
        name: "Vocal s",
        values: &[6500.0, -30.0, 8.0, 100.0],
    },
    Preset {
        name: "Hard",
        values: &[5000.0, -36.0, 14.0, 100.0],
    },
    Preset {
        name: "Gentle",
        values: &[7500.0, -24.0, 4.0, 100.0],
    },
    Preset {
        name: "Cymbal",
        values: &[9000.0, -20.0, 6.0, 100.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlDeesserParams::default();
    let fields = [&p.freq, &p.threshold, &p.range, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlDeesser {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-deesser";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL De-esser: split-band de-esser");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Deesser,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlDeesser);
