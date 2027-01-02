//! KL Gate: KL Studio's own noise gate — a peak detector over both channels, a hold time before it closes, and the
//! closed level set by the range in dB (a gate at -80 dB is a mute).

use std::sync::Arc;

use nih_plug::prelude::*;

/// The gate's parameters.
#[derive(Params)]
pub struct KlGateParams {
    /// The level the gate opens at, in dB.
    #[id = "thresh"]
    pub threshold: FloatParam,
    /// How far down the closed level goes, in dB (0: the sound passes untouched).
    #[id = "range"]
    pub range: FloatParam,
    /// How fast the gate opens, in milliseconds.
    #[id = "attack"]
    pub attack: FloatParam,
    /// How fast it closes, in milliseconds.
    #[id = "rel"]
    pub release: FloatParam,
    /// How long it stays open after the level falls below the threshold, in milliseconds.
    #[id = "hold"]
    pub hold: FloatParam,
}

impl Default for KlGateParams {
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
            range: FloatParam::new(
                "Range",
                -40.0,
                FloatRange::Linear {
                    min: -80.0,
                    max: 0.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            attack: FloatParam::new(
                "Attack",
                1.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 50.0,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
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
            hold: FloatParam::new(
                "Hold",
                20.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 500.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
        }
    }
}

/// The plugin.
#[derive(Default)]
pub struct KlGate {
    params: Arc<KlGateParams>,
    sample_rate: f32,
    /// The gain, 1 while open.
    gain: f32,
    /// Samples left of the hold time.
    hold: u32,
}

impl Plugin for KlGate {
    const NAME: &'static str = "KL Gate";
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
        self.gain = 0.0;
        self.hold = 0;
        true
    }

    fn reset(&mut self) {
        self.gain = 0.0;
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
        let rate = self.sample_rate.max(1.0);
        for i in 0..samples {
            let threshold = self.params.threshold.smoothed.next();
            let range = self.params.range.smoothed.next().min(0.0);
            let attack = self.params.attack.smoothed.next().max(0.05);
            let release = self.params.release.smoothed.next().max(0.5);
            let hold_ms = self.params.hold.smoothed.next().max(0.0);

            let mut peak = 0.0f32;
            for channel in channels.iter() {
                peak = peak.max(channel[i].abs());
            }
            let level_db = 20.0 * peak.max(1e-9).log10();
            if level_db > threshold {
                self.hold = (hold_ms * 0.001 * rate) as u32;
            } else if self.hold > 0 {
                self.hold -= 1;
            }
            let target = match level_db > threshold || self.hold > 0 {
                true => 1.0,
                false => 10f32.powf(range / 20.0),
            };
            let ms = match target > self.gain {
                true => attack,
                false => release,
            };
            let coef = (-1.0 / (ms * 0.001 * rate)).exp();
            self.gain = target + (self.gain - target) * coef;

            for channel in channels.iter_mut() {
                channel[i] *= self.gain;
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
        name: "Vocal gate",
        values: &[-45.0, -60.0, 1.0, 120.0, 20.0],
    },
    Preset {
        name: "Drum gate",
        values: &[-30.0, -80.0, 0.5, 60.0, 10.0],
    },
    Preset {
        name: "Gentle",
        values: &[-50.0, -20.0, 2.0, 250.0, 50.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlGateParams::default();
    let fields = [&p.threshold, &p.range, &p.attack, &p.release, &p.hold];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlGate {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-gate";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Gate: noise gate");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Gate,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlGate);
