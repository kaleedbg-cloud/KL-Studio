//! KL Limiter: KL Studio's own look-ahead brickwall limiter for a master bus. The gain drops the instant a peak over
//! the ceiling comes in, holds for the look-ahead time while that peak travels through the delay line, and then
//! recovers at the release time.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The limiter's parameters.
#[derive(Params)]
pub struct KlLimiterParams {
    /// The highest level that gets out, in dB.
    #[id = "ceil"]
    pub ceiling: FloatParam,
    /// How fast the gain comes back after a peak, in milliseconds.
    #[id = "rel"]
    pub release: FloatParam,
    /// How far ahead the gain is lowered before a peak arrives, in milliseconds.
    #[id = "look"]
    pub lookahead: FloatParam,
}

impl Default for KlLimiterParams {
    fn default() -> Self {
        Self {
            ceiling: FloatParam::new(
                "Ceiling",
                -0.3,
                FloatRange::Linear {
                    min: -12.0,
                    max: 0.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            release: FloatParam::new(
                "Release",
                80.0,
                FloatRange::Skewed {
                    min: 1.0,
                    max: 1000.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            lookahead: FloatParam::new(
                "Look-ahead",
                5.0,
                FloatRange::Linear {
                    min: 0.5,
                    max: 10.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
        }
    }
}

/// The plugin.
#[derive(Default)]
pub struct KlLimiter {
    params: Arc<KlLimiterParams>,
    sample_rate: f32,
    /// The look-ahead delay line, one buffer per channel, made in `initialize`.
    delay: Vec<Vec<f32>>,
    /// Where the delay line's next sample goes.
    write: usize,
    /// The gain, 1 or less.
    gain: f32,
    /// Samples the gain is still held at its last reduction for.
    hold: u32,
}

impl Plugin for KlLimiter {
    const NAME: &'static str = "KL Limiter";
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
        let lookahead = (self.params.lookahead.value() * 0.001 * self.sample_rate)
            .round()
            .max(1.0) as usize;
        self.delay = vec![vec![0.0; lookahead]; 2];
        self.write = 0;
        self.gain = 1.0;
        self.hold = 0;
        true
    }

    fn reset(&mut self) {
        for line in &mut self.delay {
            line.fill(0.0);
        }
        self.write = 0;
        self.gain = 1.0;
        self.hold = 0;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let samples = buffer.samples();
        let channels = buffer.as_slice();
        if self.delay.is_empty() || self.delay.len() < channels.len() {
            return ProcessStatus::Normal;
        }
        let len = self.delay[0].len();
        let rate = self.sample_rate.max(1.0);
        for i in 0..samples {
            let ceiling_db = self.params.ceiling.smoothed.next();
            let release = self.params.release.smoothed.next().max(0.5);
            let ceiling = 10f32.powf(ceiling_db / 20.0);

            let mut peak = 0.0f32;
            for channel in channels.iter() {
                peak = peak.max(channel[i].abs());
            }
            let target = match peak > ceiling {
                true => ceiling / peak,
                false => 1.0,
            };
            if target < self.gain {
                // Straight down, and held while the peak crosses the delay line.
                self.gain = target;
                self.hold = len as u32;
            } else if self.hold > 0 {
                self.hold -= 1;
            } else {
                let coef = (-1.0 / (release * 0.001 * rate)).exp();
                self.gain += (1.0 - self.gain) * (1.0 - coef);
            }

            for (c, channel) in channels.iter_mut().enumerate() {
                let line = &mut self.delay[c];
                let delayed = line[self.write];
                line[self.write] = channel[i];
                channel[i] = delayed * self.gain;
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
        name: "Master -0.3 dB",
        values: &[-0.3, 80.0, 5.0],
    },
    Preset {
        name: "Master -1.0 dB",
        values: &[-1.0, 150.0, 5.0],
    },
    Preset {
        name: "Loud",
        values: &[-0.1, 40.0, 10.0],
    },
    Preset {
        name: "Transparent",
        values: &[-0.5, 300.0, 3.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlLimiterParams::default();
    let fields = [&p.ceiling, &p.release, &p.lookahead];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlLimiter {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-limiter";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Limiter: look-ahead limiter");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Limiter,
        ClapFeature::Mastering,
    ];
}

os_plugkit::linked_clap_entry!(KlLimiter);
