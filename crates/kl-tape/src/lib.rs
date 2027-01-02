//! KL Tape: KL Studio's own tape saturation — a tanh curve driven by the drive knob, a one-pole tone control after it
//! and a dry/wet mix, with the level held as the drive goes up.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The tape's parameters.
#[derive(Params)]
pub struct KlTapeParams {
    /// How hard the signal is driven into the curve, in dB.
    #[id = "drive"]
    pub drive: FloatParam,
    /// The tone after the curve: 0 % dark, 100 % open, in percent.
    #[id = "tone"]
    pub tone: FloatParam,
    /// The output level, in dB.
    #[id = "out"]
    pub output: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlTapeParams {
    fn default() -> Self {
        Self {
            drive: FloatParam::new(
                "Drive",
                6.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 30.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            tone: FloatParam::new(
                "Tone",
                70.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            output: FloatParam::new(
                "Output",
                0.0,
                FloatRange::Linear {
                    min: -12.0,
                    max: 12.0,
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
pub struct KlTape {
    params: Arc<KlTapeParams>,
    sample_rate: f32,
    /// The one-pole tone filter's state, per channel.
    low: [f32; 2],
}

impl Plugin for KlTape {
    const NAME: &'static str = "KL Tape";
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
        true
    }

    fn reset(&mut self) {
        self.low = [0.0; 2];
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
            let drive_db = self.params.drive.smoothed.next();
            let tone = self.params.tone.smoothed.next() / 100.0;
            let output = 10f32.powf(self.params.output.smoothed.next() / 20.0);
            let mix = self.params.mix.smoothed.next() / 100.0;

            let gain = 10f32.powf(drive_db / 20.0);
            // 200 Hz to 20 kHz, logarithmically.
            let cutoff = 200.0 * (100.0f32).powf(tone);
            let coef = (-2.0 * std::f32::consts::PI * cutoff / rate)
                .exp()
                .clamp(0.0, 0.9999);

            for (c, channel) in channels.iter_mut().enumerate() {
                let dry = channel[i];
                // The curve, held to the same level as the drive goes up.
                let sat = (dry * gain).tanh() / gain.sqrt();
                let low = self.low[c];
                let filtered = sat + (low - sat) * coef;
                self.low[c] = filtered;
                let wet = filtered * output;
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
        name: "Warm tape",
        values: &[6.0, 70.0, 0.0, 100.0],
    },
    Preset {
        name: "Hot",
        values: &[15.0, 55.0, -3.0, 100.0],
    },
    Preset {
        name: "Crunch",
        values: &[24.0, 80.0, -6.0, 100.0],
    },
    Preset {
        name: "Subtle",
        values: &[3.0, 85.0, 0.0, 100.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlTapeParams::default();
    let fields = [&p.drive, &p.tone, &p.output, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlTape {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-tape";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Tape: tape saturation");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Distortion,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlTape);
