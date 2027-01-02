//! KL Imager: KL Studio's own stereo imager — the side signal's width and a mono bass, a high-pass on the side signal
//! below the chosen frequency so the lows stay in the middle.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The imager's parameters.
#[derive(Params)]
pub struct KlImagerParams {
    /// The side signal's level, in percent (100 keeps the stereo image as it is).
    #[id = "width"]
    pub width: FloatParam,
    /// The side signal is high-passed below this, in Hz (0 turns it off).
    #[id = "bass"]
    pub bass: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlImagerParams {
    fn default() -> Self {
        Self {
            width: FloatParam::new(
                "Width",
                120.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 200.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            bass: FloatParam::new(
                "Mono bass",
                120.0,
                FloatRange::Skewed {
                    min: 0.0,
                    max: 500.0,
                    factor: FloatRange::skew_factor(-1.0),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" Hz")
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
pub struct KlImager {
    params: Arc<KlImagerParams>,
    sample_rate: f32,
    /// The side signal's low end, the high-pass's state.
    side_low: f32,
}

impl Plugin for KlImager {
    const NAME: &'static str = "KL Imager";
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
        self.side_low = 0.0;
        true
    }

    fn reset(&mut self) {
        self.side_low = 0.0;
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
        let (head, tail) = channels.split_at_mut(1);
        let pairs = head[0].iter_mut().zip(tail[0].iter_mut()).take(samples);
        for (left_ch, right_ch) in pairs {
            let width = self.params.width.smoothed.next() / 100.0;
            let bass = self.params.bass.smoothed.next().max(0.0);
            let mix = self.params.mix.smoothed.next() / 100.0;

            let (l, r) = (*left_ch, *right_ch);
            let mid = (l + r) * 0.5;
            let mut side = (l - r) * 0.5;
            // The side signal's lows taken out: what is below `bass` stays in the middle.
            let coef = (-2.0 * std::f32::consts::PI * bass.max(1.0) / rate).exp();
            let low = side + (self.side_low - side) * coef;
            self.side_low = low;
            if bass > 0.0 {
                side -= low;
            }
            side *= width;
            let (wet_l, wet_r) = (mid + side, mid - side);
            *left_ch = l + (wet_l - l) * mix;
            *right_ch = r + (wet_r - r) * mix;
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
        name: "Wide",
        values: &[140.0, 120.0, 100.0],
    },
    Preset {
        name: "Mono bass",
        values: &[110.0, 250.0, 100.0],
    },
    Preset {
        name: "Narrow",
        values: &[70.0, 0.0, 100.0],
    },
    Preset {
        name: "Wide master",
        values: &[130.0, 80.0, 100.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlImagerParams::default();
    let fields = [&p.width, &p.bass, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlImager {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-imager";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Imager: stereo imager");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
        ClapFeature::Mastering,
    ];
}

os_plugkit::linked_clap_entry!(KlImager);
