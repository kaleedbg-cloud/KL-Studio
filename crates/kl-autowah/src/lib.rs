//! KL Autowah: KL Studio's own envelope filter — a state-variable band-pass whose cutoff the input's own level
//! opens, the classic wah that follows the playing.

use std::f32::consts::PI;
use std::sync::Arc;

use nih_plug::prelude::*;

/// The autowah's parameters.
#[derive(Params)]
pub struct KlAutowahParams {
    /// The cutoff with no input (the closed pedal), in Hz.
    #[id = "freq"]
    pub freq: FloatParam,
    /// How far the input opens the filter, in percent.
    #[id = "depth"]
    pub depth: FloatParam,
    /// The resonance, in percent.
    #[id = "reso"]
    pub reso: FloatParam,
    /// How fast the filter follows the level, in milliseconds.
    #[id = "speed"]
    pub speed: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlAutowahParams {
    fn default() -> Self {
        Self {
            freq: FloatParam::new(
                "Frequency",
                350.0,
                FloatRange::Skewed {
                    min: 100.0,
                    max: 3000.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            depth: FloatParam::new(
                "Depth",
                70.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            reso: FloatParam::new(
                "Resonance",
                60.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 95.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            speed: FloatParam::new(
                "Speed",
                15.0,
                FloatRange::Skewed {
                    min: 1.0,
                    max: 200.0,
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
pub struct KlAutowah {
    params: Arc<KlAutowahParams>,
    sample_rate: f32,
    /// The state-variable filter's low and band outputs, per channel.
    low: [f32; 2],
    band: [f32; 2],
    /// The envelope follower's level.
    env: f32,
}

impl Plugin for KlAutowah {
    const NAME: &'static str = "KL Autowah";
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
        self.band = [0.0; 2];
        self.env = 0.0;
        true
    }

    fn reset(&mut self) {
        self.low = [0.0; 2];
        self.band = [0.0; 2];
        self.env = 0.0;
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
            let base = self.params.freq.smoothed.next().max(50.0);
            let depth = self.params.depth.smoothed.next() / 100.0;
            let reso = self.params.reso.smoothed.next() / 100.0;
            let speed = self.params.speed.smoothed.next().max(0.5);
            let mix = self.params.mix.smoothed.next() / 100.0;

            // The envelope: the input's peak, smoothed at `speed`.
            let mut peak = 0.0f32;
            for channel in channels.iter() {
                peak = peak.max(channel[i].abs());
            }
            let coef = (-1.0 / (speed * 0.001 * rate)).exp();
            self.env = peak + (self.env - peak) * coef;

            // The cutoff the envelope opens to: up to four octaves over the base.
            let cutoff = (base * (1.0 + depth * self.env * 15.0)).clamp(50.0, rate * 0.45);
            let f = (2.0 * (PI * cutoff / rate).sin()).clamp(0.0, 1.5);
            let q = 1.0 - reso * 0.95;

            for (c, channel) in channels.iter_mut().enumerate() {
                let x = channel[i];
                self.low[c] += f * self.band[c];
                let high = x - self.low[c] - q * self.band[c];
                self.band[c] += f * high;
                let wet = self.band[c];
                channel[i] = x + (wet - x) * mix;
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
        name: "Classic wah",
        values: &[350.0, 70.0, 60.0, 15.0, 100.0],
    },
    Preset {
        name: "Funk",
        values: &[500.0, 90.0, 75.0, 8.0, 100.0],
    },
    Preset {
        name: "Talk box",
        values: &[250.0, 60.0, 85.0, 30.0, 100.0],
    },
    Preset {
        name: "Subtle",
        values: &[400.0, 35.0, 40.0, 40.0, 80.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlAutowahParams::default();
    let fields = [&p.freq, &p.depth, &p.reso, &p.speed, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlAutowah {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-autowah";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Autowah: envelope filter");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Filter,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlAutowah);
