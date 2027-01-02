//! KL Tremolo: KL Studio's own tremolo — a sine LFO on the level, with a phase between the two channels so that at
//! 180° it autopans, and a depth and rate to set.

use std::f32::consts::TAU;
use std::sync::Arc;

use nih_plug::prelude::*;

/// The tremolo's parameters.
#[derive(Params)]
pub struct KlTremoloParams {
    /// The LFO's rate, in Hz.
    #[id = "rate"]
    pub rate: FloatParam,
    /// How far the level swings, in percent.
    #[id = "depth"]
    pub depth: FloatParam,
    /// The right channel's lead, in degrees (180 is autopan).
    #[id = "phase"]
    pub phase: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlTremoloParams {
    fn default() -> Self {
        Self {
            rate: FloatParam::new(
                "Rate",
                4.0,
                FloatRange::Skewed {
                    min: 0.05,
                    max: 20.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            depth: FloatParam::new(
                "Depth",
                60.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            phase: FloatParam::new(
                "Stereo phase",
                0.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 180.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" °")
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
pub struct KlTremolo {
    params: Arc<KlTremoloParams>,
    sample_rate: f32,
    /// The LFO's phase, 0..1.
    phase: f32,
}

impl Plugin for KlTremolo {
    const NAME: &'static str = "KL Tremolo";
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
        self.phase = 0.0;
        true
    }

    fn reset(&mut self) {
        self.phase = 0.0;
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
            let freq = self.params.rate.smoothed.next().max(0.01);
            let depth = self.params.depth.smoothed.next() / 100.0;
            let offset = self.params.phase.smoothed.next() / 360.0;
            let mix = self.params.mix.smoothed.next() / 100.0;

            self.phase = (self.phase + freq / rate).fract();
            for (c, channel) in channels.iter_mut().enumerate() {
                let angle = (self.phase + offset * c as f32) * TAU;
                // 1 at the top of the swing, 1 - depth at the bottom.
                let swing = 1.0 - depth * (0.5 - 0.5 * angle.cos());
                let dry = channel[i];
                channel[i] = dry + (dry * swing - dry) * mix;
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
        name: "Slow",
        values: &[0.8, 50.0, 0.0, 100.0],
    },
    Preset {
        name: "Autopan",
        values: &[3.0, 70.0, 180.0, 100.0],
    },
    Preset {
        name: "Fast",
        values: &[8.0, 40.0, 0.0, 100.0],
    },
    Preset {
        name: "Wobble",
        values: &[5.0, 100.0, 180.0, 100.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlTremoloParams::default();
    let fields = [&p.rate, &p.depth, &p.phase, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlTremolo {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-tremolo";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Tremolo: tremolo and autopan");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Tremolo,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlTremolo);
