//! KL Pump: KL Studio's own pumping / trance gate — an LFO pulls the level down once a cycle, with a curve that goes
//! from a smooth sine (the sidechain "pump" of dance music) to a hard square (a rhythmic gate).

use std::f32::consts::TAU;
use std::sync::Arc;

use nih_plug::prelude::*;

/// The pump's parameters.
#[derive(Params)]
pub struct KlPumpParams {
    /// The LFO's rate, in Hz.
    #[id = "rate"]
    pub rate: FloatParam,
    /// How far the level is pulled down, in percent.
    #[id = "depth"]
    pub depth: FloatParam,
    /// The curve: 0 % a smooth sine, 100 % a hard gate.
    #[id = "shape"]
    pub shape: FloatParam,
    /// The right channel's lead, in degrees.
    #[id = "phase"]
    pub phase: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlPumpParams {
    fn default() -> Self {
        Self {
            rate: FloatParam::new(
                "Rate",
                2.0,
                FloatRange::Skewed {
                    min: 0.25,
                    max: 16.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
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
            shape: FloatParam::new(
                "Shape",
                20.0,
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
pub struct KlPump {
    params: Arc<KlPumpParams>,
    sample_rate: f32,
    /// The LFO's phase, 0..1.
    phase: f32,
}

impl Plugin for KlPump {
    const NAME: &'static str = "KL Pump";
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
            let freq = self.params.rate.smoothed.next().max(0.05);
            let depth = self.params.depth.smoothed.next() / 100.0;
            let shape = self.params.shape.smoothed.next() / 100.0;
            let offset = self.params.phase.smoothed.next() / 360.0;
            let mix = self.params.mix.smoothed.next() / 100.0;

            self.phase = (self.phase + freq / rate).fract();
            for (c, channel) in channels.iter_mut().enumerate() {
                let angle = (self.phase + offset * c as f32) * TAU;
                // 0 at the bottom of the swing, 1 at the top: a sine, squared by `shape` towards a gate.
                let sine = 0.5 - 0.5 * angle.cos();
                let curve = (sine).powf(1.0 + shape * 7.0);
                let gain = 1.0 - depth * (1.0 - curve);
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
        name: "House pump",
        values: &[2.0, 70.0, 15.0, 0.0, 100.0],
    },
    Preset {
        name: "Deep pump",
        values: &[1.0, 90.0, 5.0, 0.0, 100.0],
    },
    Preset {
        name: "Trance gate",
        values: &[4.0, 100.0, 85.0, 0.0, 100.0],
    },
    Preset {
        name: "Wide gate",
        values: &[3.0, 100.0, 80.0, 180.0, 100.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlPumpParams::default();
    let fields = [&p.rate, &p.depth, &p.shape, &p.phase, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlPump {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-pump";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Pump: pumping and trance gate");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Tremolo,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlPump);
