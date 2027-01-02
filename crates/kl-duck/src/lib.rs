//! KL Duck: KL Studio's own sidechain ducker — the module's own level is pulled down while the channel picked in the
//! card's `Sidechain` menu is loud, the classic bass-under-the-kick duck. With no sidechain feeding it, its own input
//! is the detector, so it works as an ordinary downward compressor too.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The ducker's parameters.
#[derive(Params)]
pub struct KlDuckParams {
    /// The sidechain's level the ducking starts at, in dB.
    #[id = "thresh"]
    pub threshold: FloatParam,
    /// The most the level is pulled down, in dB.
    #[id = "depth"]
    pub depth: FloatParam,
    /// How fast it ducks, in milliseconds.
    #[id = "attack"]
    pub attack: FloatParam,
    /// How fast it comes back, in milliseconds.
    #[id = "rel"]
    pub release: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlDuckParams {
    fn default() -> Self {
        Self {
            threshold: FloatParam::new(
                "Threshold",
                -24.0,
                FloatRange::Linear {
                    min: -60.0,
                    max: 0.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            depth: FloatParam::new(
                "Depth",
                12.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 48.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            attack: FloatParam::new(
                "Attack",
                5.0,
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
                    min: 10.0,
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
pub struct KlDuck {
    params: Arc<KlDuckParams>,
    sample_rate: f32,
    /// The reduction in dB (positive), smoothed.
    reduction_db: f32,
}

impl Plugin for KlDuck {
    const NAME: &'static str = "KL Duck";
    const VENDOR: &'static str = "KL Studio";
    const URL: &'static str = "https://github.com/kaleedbg-cloud/KL-Studio";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(2),
        main_output_channels: NonZeroU32::new(2),
        aux_input_ports: &[new_nonzero_u32(2)],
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
        aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let samples = buffer.samples();
        let channels = buffer.as_slice();
        let side = aux.inputs.first_mut().map(|b| b.as_slice());
        let rate = self.sample_rate.max(1.0);
        for i in 0..samples {
            let threshold = self.params.threshold.smoothed.next();
            let depth = self.params.depth.smoothed.next().max(0.0);
            let attack = self.params.attack.smoothed.next().max(0.05);
            let release = self.params.release.smoothed.next().max(1.0);
            let mix = self.params.mix.smoothed.next() / 100.0;

            // The detector: the sidechain's peak, or the module's own when no sidechain feeds it.
            let mut side_peak = 0.0f32;
            if let Some(lines) = &side {
                for line in lines.iter() {
                    side_peak = side_peak.max(line.get(i).copied().unwrap_or(0.0).abs());
                }
            }
            let peak = match side_peak > 0.0 {
                true => side_peak,
                false => {
                    let mut own = 0.0f32;
                    for line in channels.iter() {
                        own = own.max(line[i].abs());
                    }
                    own
                }
            };
            let level_db = 20.0 * peak.max(1e-9).log10();
            // Over the threshold the duck deepens with the level, up to `depth`.
            let target = ((level_db - threshold) * (depth / 12.0)).clamp(0.0, depth);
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
        name: "Kick duck",
        values: &[-24.0, 12.0, 5.0, 150.0, 100.0],
    },
    Preset {
        name: "Deep duck",
        values: &[-30.0, 24.0, 3.0, 250.0, 100.0],
    },
    Preset {
        name: "Gentle",
        values: &[-18.0, 6.0, 10.0, 300.0, 100.0],
    },
    Preset {
        name: "Pumping",
        values: &[-36.0, 36.0, 1.0, 400.0, 100.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlDuckParams::default();
    let fields = [&p.threshold, &p.depth, &p.attack, &p.release, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlDuck {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-duck";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Duck: sidechain ducker");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Compressor,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlDuck);
