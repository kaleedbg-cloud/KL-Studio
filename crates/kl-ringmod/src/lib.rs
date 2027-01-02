//! KL Ring Mod: KL Studio's own ring modulator — the signal multiplied by a sine carrier, with the carrier's
//! frequency, a little of the dry signal mixed back and the stereo offset between the two sides.

use std::f32::consts::TAU;
use std::sync::Arc;

use nih_plug::prelude::*;

/// The ring modulator's parameters.
#[derive(Params)]
pub struct KlRingModParams {
    /// The carrier's frequency, in Hz.
    #[id = "freq"]
    pub freq: FloatParam,
    /// The right channel's carrier offset, in Hz (a stereo wobble).
    #[id = "offset"]
    pub offset: FloatParam,
    /// Dry/wet, in percent (0 % is the dry signal, 100 % the modulated one).
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlRingModParams {
    fn default() -> Self {
        Self {
            freq: FloatParam::new(
                "Frequency",
                440.0,
                FloatRange::Skewed {
                    min: 20.0,
                    max: 4000.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            offset: FloatParam::new(
                "Stereo offset",
                0.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 50.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" Hz")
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
pub struct KlRingMod {
    params: Arc<KlRingModParams>,
    sample_rate: f32,
    /// The carrier's phase, 0..1.
    phase: f32,
}

impl Plugin for KlRingMod {
    const NAME: &'static str = "KL Ring Mod";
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
            let freq = self.params.freq.smoothed.next().max(1.0);
            let offset = self.params.offset.smoothed.next().max(0.0);
            let mix = self.params.mix.smoothed.next() / 100.0;

            self.phase = (self.phase + freq / rate).fract();
            for (c, channel) in channels.iter_mut().enumerate() {
                let angle = (self.phase + offset * c as f32 * 1.0 / freq) * TAU;
                let carrier = angle.sin();
                let dry = channel[i];
                let wet = dry * carrier;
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
        name: "Robot",
        values: &[60.0, 0.0, 100.0],
    },
    Preset {
        name: "Bell",
        values: &[880.0, 3.0, 100.0],
    },
    Preset {
        name: "Tremolo-ish",
        values: &[8.0, 0.0, 40.0],
    },
    Preset {
        name: "Sci-fi",
        values: &[1200.0, 25.0, 100.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlRingModParams::default();
    let fields = [&p.freq, &p.offset, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlRingMod {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-ringmod";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Ring Mod: ring modulator");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Distortion,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlRingMod);
