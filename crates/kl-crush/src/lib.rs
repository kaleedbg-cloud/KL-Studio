//! KL Crush: KL Studio's own bitcrusher — the sample is held for `Downsample` samples and quantised to `Bits` bits,
//! the lo-fi sound of an old sampler.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The bitcrusher's parameters.
#[derive(Params)]
pub struct KlCrushParams {
    /// The bit depth, in bits.
    #[id = "bits"]
    pub bits: FloatParam,
    /// How many samples each value is held for.
    #[id = "down"]
    pub downsample: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlCrushParams {
    fn default() -> Self {
        Self {
            bits: FloatParam::new(
                "Bits",
                8.0,
                FloatRange::Linear {
                    min: 2.0,
                    max: 16.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" bit")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            downsample: FloatParam::new(
                "Downsample",
                4.0,
                FloatRange::Linear {
                    min: 1.0,
                    max: 32.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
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
pub struct KlCrush {
    params: Arc<KlCrushParams>,
    sample_rate: f32,
    /// What the held sample is, per channel, and how many samples it has been held for.
    held: [f32; 2],
    counter: u32,
}

impl Plugin for KlCrush {
    const NAME: &'static str = "KL Crush";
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
        self.held = [0.0; 2];
        self.counter = 0;
        true
    }

    fn reset(&mut self) {
        self.held = [0.0; 2];
        self.counter = 0;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let samples = buffer.samples();
        let channels = buffer.as_slice();
        for i in 0..samples {
            let bits = self.params.bits.smoothed.next().clamp(2.0, 24.0);
            let downsample = self.params.downsample.smoothed.next().clamp(1.0, 64.0) as u32;
            let mix = self.params.mix.smoothed.next() / 100.0;

            // The quantiser's step: the range -1..1 split into 2^bits steps.
            let levels = 2f32.powf(bits);
            let step = 2.0 / levels;

            if self.counter == 0 {
                for (c, channel) in channels.iter().enumerate() {
                    let x = channel[i].clamp(-1.0, 1.0);
                    self.held[c] = (x / step).round() * step;
                }
            }
            self.counter = (self.counter + 1) % downsample.max(1);

            for (c, channel) in channels.iter_mut().enumerate() {
                let dry = channel[i];
                channel[i] = dry + (self.held[c] - dry) * mix;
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
        name: "Lo-fi",
        values: &[8.0, 4.0, 100.0],
    },
    Preset {
        name: "Telephone",
        values: &[5.0, 8.0, 100.0],
    },
    Preset {
        name: "Subtle",
        values: &[12.0, 2.0, 60.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlCrushParams::default();
    let fields = [&p.bits, &p.downsample, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlCrush {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-crush";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Crush: bitcrusher");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Distortion,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlCrush);
