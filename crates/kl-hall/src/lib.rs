//! KL Hall: KL Studio's own hall reverb — four delay lines in a feedback delay network, mixed through a Householder
//! matrix so the echoes turn into a dense tail, each line damped by its own low-pass, and the two sides taken from
//! different lines so the tail is wide.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The four lines' lengths at 44.1 kHz, mutually prime so they do not line up.
const LENGTHS: [usize; 4] = [1237, 1381, 1607, 1913];

/// The hall's parameters.
#[derive(Params)]
pub struct KlHallParams {
    /// The room's size, in percent: the lines' lengths scale with it.
    #[id = "size"]
    pub size: FloatParam,
    /// How long the tail lasts, in percent.
    #[id = "decay"]
    pub decay: FloatParam,
    /// How fast the highs die away, in percent.
    #[id = "damp"]
    pub damping: FloatParam,
    /// The delay before the tail, in milliseconds.
    #[id = "predel"]
    pub predelay: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlHallParams {
    fn default() -> Self {
        Self {
            size: FloatParam::new(
                "Room size",
                60.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(50.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            decay: FloatParam::new(
                "Decay",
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
                45.0,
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
                15.0,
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
                25.0,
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

/// The plugin.
#[derive(Default)]
pub struct KlHall {
    params: Arc<KlHallParams>,
    sample_rate: f32,
    /// The four delay lines and where the next sample goes in each.
    lines: [Vec<f32>; 4],
    write: [usize; 4],
    /// Each line's low-pass state.
    low: [f32; 4],
    /// The pre-delay line and where the next sample goes.
    pre: Vec<f32>,
    pre_write: usize,
    made: bool,
}

impl KlHall {
    fn clear(&mut self) {
        for i in 0..4 {
            self.lines[i].fill(0.0);
            self.write[i] = 0;
            self.low[i] = 0.0;
        }
        self.pre.fill(0.0);
        self.pre_write = 0;
    }
}

impl Plugin for KlHall {
    const NAME: &'static str = "KL Hall";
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
        let scale = (self.sample_rate / 44100.0).max(1.0);
        for (i, &length) in LENGTHS.iter().enumerate() {
            let len = (length as f32 * 2.0 * scale) as usize + 4;
            self.lines[i] = vec![0.0; len];
        }
        self.pre = vec![0.0; (0.2 * self.sample_rate) as usize + 4];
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
        let scale = (rate / 44100.0).max(1.0);
        let (head, tail) = channels.split_at_mut(1);
        let pairs = head[0].iter_mut().zip(tail[0].iter_mut()).take(samples);
        for (left_ch, right_ch) in pairs {
            let size = self.params.size.smoothed.next() / 100.0;
            let decay = self.params.decay.smoothed.next() / 100.0;
            let damping = self.params.damping.smoothed.next() / 100.0;
            let predelay = self.params.predelay.smoothed.next();
            let mix = self.params.mix.smoothed.next() / 100.0;

            // The mono sum feeds the network; the two sides are the dry signal kept as it is.
            let mono = (*left_ch + *right_ch) * 0.5;

            // The pre-delay line.
            let pre_at = (self.pre_write + self.pre.len()
                - ((predelay * 0.001 * rate) as usize).min(self.pre.len() - 1))
                % self.pre.len();
            let delayed = self.pre[pre_at];
            self.pre[self.pre_write] = mono;
            self.pre_write = (self.pre_write + 1) % self.pre.len();

            // Each line's delay: its base length, scaled by the size.
            let mut v = [0.0f32; 4];
            for line in 0..4 {
                let len = (LENGTHS[line] as f32 * (0.5 + size) * scale) as usize;
                let len = len.clamp(2, self.lines[line].len() - 1);
                let at = (self.write[line] + self.lines[line].len() - len) % self.lines[line].len();
                let out = self.lines[line][at];
                // The line's damping, a one-pole low-pass.
                self.low[line] = out + (self.low[line] - out) * (1.0 - damping * 0.9);
                v[line] = self.low[line];
            }
            // The Householder matrix: y = v - (2/4) * sum(v), which mixes the four without a gain build-up.
            let sum = v[0] + v[1] + v[2] + v[3];
            let feedback = 0.5 + 0.45 * decay;
            for (line, &v_line) in v.iter().enumerate() {
                let mixed = v_line - 0.5 * sum;
                self.lines[line][self.write[line]] = delayed * 0.3 + mixed * feedback;
                self.write[line] = (self.write[line] + 1) % self.lines[line].len();
            }
            // The two sides take different pairs of lines, so the tail is wide.
            let wet_l = (v[0] + v[2]) * 0.6;
            let wet_r = (v[1] + v[3]) * 0.6;
            *left_ch += (wet_l - *left_ch) * mix;
            *right_ch += (wet_r - *right_ch) * mix;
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
        name: "Concert hall",
        values: &[80.0, 80.0, 40.0, 25.0, 30.0],
    },
    Preset {
        name: "Plate",
        values: &[35.0, 65.0, 25.0, 0.0, 22.0],
    },
    Preset {
        name: "Cathedral",
        values: &[100.0, 95.0, 30.0, 50.0, 40.0],
    },
    Preset {
        name: "Small room",
        values: &[20.0, 45.0, 60.0, 5.0, 18.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlHallParams::default();
    let fields = [&p.size, &p.decay, &p.damping, &p.predelay, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlHall {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-hall";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Hall: feedback-delay-network reverb");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Reverb,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlHall);
