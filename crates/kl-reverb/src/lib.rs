//! KL Reverb: KL Studio's own algorithmic reverb — eight parallel comb filters into four series all-pass filters per
//! channel (the Freeverb arrangement), with room size, damping, stereo width, pre-delay and a dry/wet mix.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The comb filters' lengths at 44.1 kHz.
const COMB_TUNING: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
/// The all-pass filters' lengths at 44.1 kHz.
const ALLPASS_TUNING: [usize; 4] = [556, 441, 341, 225];
/// The right channel's extra length, so the two sides differ.
const STEREO_SPREAD: usize = 23;

/// The reverb's parameters.
#[derive(Params)]
pub struct KlReverbParams {
    /// The room's size (the combs' feedback).
    #[id = "size"]
    pub size: FloatParam,
    /// How quickly the highs die away, in percent.
    #[id = "damp"]
    pub damping: FloatParam,
    /// The stereo width, in percent.
    #[id = "width"]
    pub width: FloatParam,
    /// The delay before the reverb, in milliseconds.
    #[id = "predel"]
    pub predelay: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlReverbParams {
    fn default() -> Self {
        Self {
            size: FloatParam::new(
                "Room size",
                70.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(50.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            damping: FloatParam::new(
                "Damping",
                50.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(50.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            width: FloatParam::new(
                "Width",
                100.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(50.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            predelay: FloatParam::new(
                "Pre-delay",
                10.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 200.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(50.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            mix: FloatParam::new(
                "Mix",
                30.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(50.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
        }
    }
}

/// One comb filter: a delay line with a lowpass in its feedback.
struct Comb {
    buf: Vec<f32>,
    idx: usize,
    store: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            idx: 0,
            store: 0.0,
        }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.idx = 0;
        self.store = 0.0;
    }

    fn process(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let out = self.buf[self.idx];
        self.store = out * (1.0 - damp) + self.store * damp;
        self.buf[self.idx] = input + self.store * feedback;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

/// One all-pass filter.
struct Allpass {
    buf: Vec<f32>,
    idx: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            idx: 0,
        }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.idx = 0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = self.buf[self.idx];
        self.buf[self.idx] = input + out * 0.5;
        self.idx = (self.idx + 1) % self.buf.len();
        out - input
    }
}

/// The plugin.
#[derive(Default)]
pub struct KlReverb {
    params: Arc<KlReverbParams>,
    sample_rate: f32,
    /// The combs and all-passes, per channel.
    combs: [Vec<Comb>; 2],
    allpasses: [Vec<Allpass>; 2],
    /// The pre-delay lines, per channel.
    pre: [Vec<f32>; 2],
    pre_write: [usize; 2],
    made: bool,
}

impl KlReverb {
    fn clear(&mut self) {
        for side in 0..2 {
            for comb in &mut self.combs[side] {
                comb.clear();
            }
            for pass in &mut self.allpasses[side] {
                pass.clear();
            }
            self.pre[side].fill(0.0);
            self.pre_write[side] = 0;
        }
    }
}

impl Plugin for KlReverb {
    const NAME: &'static str = "KL Reverb";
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
        let scale = self.sample_rate / 44100.0;
        for side in 0..2 {
            let spread = side * STEREO_SPREAD;
            self.combs[side] = (COMB_TUNING.iter())
                .map(|&len| Comb::new(((len + spread) as f32 * scale) as usize))
                .collect();
            self.allpasses[side] = (ALLPASS_TUNING.iter())
                .map(|&len| Allpass::new(((len + spread) as f32 * scale) as usize))
                .collect();
            let predelay = (0.2 * self.sample_rate) as usize;
            self.pre[side] = vec![0.0; predelay.max(1)];
        }
        self.made = true;
        self.clear();
        true
    }

    fn reset(&mut self) {
        if self.made {
            self.clear();
        }
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        if !self.made {
            return ProcessStatus::Normal;
        }
        let samples = buffer.samples();
        let channels = buffer.as_slice();
        let rate = self.sample_rate.max(1.0);
        for i in 0..samples {
            let size = self.params.size.smoothed.next() / 100.0;
            let damping = self.params.damping.smoothed.next() / 100.0;
            let width = self.params.width.smoothed.next() / 100.0;
            let predelay = self.params.predelay.smoothed.next();
            let mix = self.params.mix.smoothed.next() / 100.0;

            // Freeverb's room size and damping, to the combs' feedback and lowpass.
            let feedback = 0.7 + 0.28 * size;
            let damp = 0.4 * damping;
            let predelay_samples =
                ((predelay * 0.001 * rate) as usize).min(self.pre[0].len().saturating_sub(1));

            let dry: [f32; 2] = [
                channels[0].get(i).copied().unwrap_or(0.0),
                channels[1].get(i).copied().unwrap_or(0.0),
            ];
            let mut wet = [0.0f32; 2];
            for side in 0..2 {
                // The pre-delay line.
                let line = &mut self.pre[side];
                let at = (self.pre_write[side] + line.len() - predelay_samples) % line.len();
                let delayed = line[at];
                line[self.pre_write[side]] = dry[side];
                self.pre_write[side] = (self.pre_write[side] + 1) % line.len();

                let input = delayed * 0.015;
                let mut sum = 0.0;
                for comb in &mut self.combs[side] {
                    sum += comb.process(input, feedback, damp);
                }
                for pass in &mut self.allpasses[side] {
                    sum = pass.process(sum);
                }
                wet[side] = sum;
            }
            // The stereo width, on the two wet signals.
            let (l, r) = (wet[0], wet[1]);
            let mid = (l + r) * 0.5;
            let side = (l - r) * 0.5 * width;
            let out = [mid + side, mid - side];
            for (c, channel) in channels.iter_mut().enumerate() {
                let d = dry[c];
                channel[i] = d + (out[c] * 3.0 - d) * mix;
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
        name: "Small room",
        values: &[30.0, 60.0, 100.0, 5.0, 20.0],
    },
    Preset {
        name: "Plate",
        values: &[60.0, 30.0, 120.0, 0.0, 25.0],
    },
    Preset {
        name: "Hall",
        values: &[85.0, 45.0, 100.0, 25.0, 35.0],
    },
    Preset {
        name: "Cathedral",
        values: &[95.0, 20.0, 100.0, 60.0, 45.0],
    },
    Preset {
        name: "Slap room",
        values: &[15.0, 70.0, 100.0, 0.0, 15.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlReverbParams::default();
    let fields = [&p.size, &p.damping, &p.width, &p.predelay, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlReverb {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-reverb";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Reverb: algorithmic reverb");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Reverb,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlReverb);
