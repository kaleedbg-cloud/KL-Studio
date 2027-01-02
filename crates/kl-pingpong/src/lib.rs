//! KL Ping-Pong: KL Studio's own ping-pong delay — the mono sum goes into the left delay line, its output into the
//! right one and back again, so the repeats bounce between the sides, with a low-pass in the loop that darkens each
//! repeat.

use std::sync::Arc;

use nih_plug::prelude::*;

/// The longest delay, in milliseconds.
const LONGEST: f32 = 1000.0;

/// The delay's parameters.
#[derive(Params)]
pub struct KlPingPongParams {
    /// The delay's time, in milliseconds.
    #[id = "time"]
    pub time: FloatParam,
    /// How much of the repeats goes back into the loop, in percent.
    #[id = "fback"]
    pub feedback: FloatParam,
    /// The low-pass in the loop: 100 % keeps every repeat bright, 0 % darkens them at once.
    #[id = "tone"]
    pub tone: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlPingPongParams {
    fn default() -> Self {
        Self {
            time: FloatParam::new(
                "Time",
                300.0,
                FloatRange::Skewed {
                    min: 10.0,
                    max: LONGEST,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_smoother(SmoothingStyle::Linear(50.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            feedback: FloatParam::new(
                "Feedback",
                45.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 95.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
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
            mix: FloatParam::new(
                "Mix",
                30.0,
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
pub struct KlPingPong {
    params: Arc<KlPingPongParams>,
    sample_rate: f32,
    /// The two delay lines and where the next sample goes.
    lines: [Vec<f32>; 2],
    write: usize,
    /// The low-pass in the loop's state.
    damped: f32,
    made: bool,
}

impl Plugin for KlPingPong {
    const NAME: &'static str = "KL Ping-Pong";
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
        let len = (LONGEST * 0.001 * self.sample_rate) as usize + 4;
        self.lines = [vec![0.0; len], vec![0.0; len]];
        self.write = 0;
        self.damped = 0.0;
        self.made = true;
        true
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.fill(0.0);
        }
        self.write = 0;
        self.damped = 0.0;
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
        let len = self.lines[0].len();
        let (head, tail) = channels.split_at_mut(1);
        let pairs = head[0].iter_mut().zip(tail[0].iter_mut()).take(samples);
        for (left_ch, right_ch) in pairs {
            let time = self.params.time.smoothed.next().clamp(1.0, LONGEST);
            let feedback = self.params.feedback.smoothed.next() / 100.0;
            let tone = self.params.tone.smoothed.next() / 100.0;
            let mix = self.params.mix.smoothed.next() / 100.0;

            let delay = ((time * 0.001 * rate) as usize).clamp(1, len - 1);
            let at = (self.write + len - delay) % len;
            let left = self.lines[0][at];
            let right = self.lines[1][at];

            // The low-pass the repeats go through: 20 Hz to 18 kHz, logarithmically.
            let cutoff = 20.0 * (900.0f32).powf(tone);
            let coef = (-2.0 * std::f32::consts::PI * cutoff / rate)
                .exp()
                .clamp(0.0, 0.9999);
            self.damped = right + (self.damped - right) * coef;

            let dry = (*left_ch + *right_ch) * 0.5;
            // The left line takes the dry signal and the right line's repeat; the right takes the left's.
            self.lines[0][self.write] = dry + self.damped * feedback;
            self.lines[1][self.write] = left * feedback;

            *left_ch += (left - *left_ch) * mix;
            *right_ch += (right - *right_ch) * mix;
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
        name: "Quarter note",
        values: &[500.0, 45.0, 70.0, 30.0],
    },
    Preset {
        name: "Slap",
        values: &[90.0, 20.0, 80.0, 25.0],
    },
    Preset {
        name: "Dub",
        values: &[380.0, 70.0, 30.0, 40.0],
    },
    Preset {
        name: "Long tail",
        values: &[750.0, 65.0, 50.0, 35.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlPingPongParams::default();
    let fields = [&p.time, &p.feedback, &p.tone, &p.mix];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlPingPong {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-pingpong";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Ping-Pong: ping-pong delay");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Delay,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlPingPong);
