//! KL Drums: KL Studio's own drum machine — eight synthesised pads (kick, snare, closed and open hat, clap, two toms
//! and a rim), played by MIDI notes 36 to 43, the General MIDI drum keys for the first five. Nothing is sampled: every
//! hit is a sine, a noise burst or both, with an envelope.

use std::f32::consts::TAU;
use std::sync::Arc;

use nih_plug::prelude::*;

/// The pad a note plays: notes 36 to 43, one pad each.
fn pad_of(note: u8) -> Option<Pad> {
    match note {
        36 => Some(Pad::Kick),
        37 => Some(Pad::Rim),
        38 => Some(Pad::Snare),
        39 => Some(Pad::Clap),
        40 => Some(Pad::TomLow),
        41 => Some(Pad::TomHigh),
        42 => Some(Pad::ClosedHat),
        43 => Some(Pad::OpenHat),
        _ => None,
    }
}

/// The eight pads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pad {
    Kick,
    Rim,
    Snare,
    Clap,
    TomLow,
    TomHigh,
    ClosedHat,
    OpenHat,
}

/// The drum machine's parameters.
#[derive(Params)]
pub struct KlDrumsParams {
    /// The output level, in dB.
    #[id = "level"]
    pub level: FloatParam,
    /// The kick's pitch, in Hz.
    #[id = "kpitch"]
    pub kick_pitch: FloatParam,
    /// The kick's decay, in milliseconds.
    #[id = "kdecay"]
    pub kick_decay: FloatParam,
    /// The snare's noise against its tone, in percent.
    #[id = "stone"]
    pub snare_tone: FloatParam,
    /// The snare's decay, in milliseconds.
    #[id = "sdecay"]
    pub snare_decay: FloatParam,
    /// The hats' decay, in milliseconds.
    #[id = "hdecay"]
    pub hat_decay: FloatParam,
}

impl Default for KlDrumsParams {
    fn default() -> Self {
        Self {
            level: FloatParam::new(
                "Level",
                -6.0,
                FloatRange::Linear {
                    min: -36.0,
                    max: 6.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
            kick_pitch: FloatParam::new(
                "Kick pitch",
                55.0,
                FloatRange::Linear {
                    min: 35.0,
                    max: 90.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            kick_decay: FloatParam::new(
                "Kick decay",
                260.0,
                FloatRange::Linear {
                    min: 40.0,
                    max: 900.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            snare_tone: FloatParam::new(
                "Snare tone",
                50.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" %")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            snare_decay: FloatParam::new(
                "Snare decay",
                180.0,
                FloatRange::Linear {
                    min: 40.0,
                    max: 600.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
            hat_decay: FloatParam::new(
                "Hat decay",
                60.0,
                FloatRange::Linear {
                    min: 15.0,
                    max: 500.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
        }
    }
}

/// One sounding hit.
#[derive(Clone, Copy)]
struct Voice {
    pad: Pad,
    active: bool,
    phase: f32,
    env: f32,
    env_coef: f32,
    pitch_env: f32,
    pitch_coef: f32,
    noise: u32,
    lowpass: f32,
    /// The clap's bursts left and their timer.
    bursts: u32,
    burst_left: u32,
    velocity: f32,
}

impl Voice {
    fn idle() -> Self {
        Self {
            pad: Pad::Kick,
            active: false,
            phase: 0.0,
            env: 0.0,
            env_coef: 0.0,
            pitch_env: 0.0,
            pitch_coef: 0.0,
            noise: 0x1234_5678,
            lowpass: 0.0,
            bursts: 0,
            burst_left: 0,
            velocity: 1.0,
        }
    }

    fn noise(&mut self) -> f32 {
        self.noise = self
            .noise
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        ((self.noise >> 9) as f32 / 4_194_304.0) - 1.0
    }

    fn trigger(&mut self, pad: Pad, velocity: f32, rate: f32, p: &KlDrumsParams) {
        let ms = |v: f32| (-1.0 / (v.max(1.0) * 0.001 * rate)).exp();
        self.pad = pad;
        self.active = true;
        self.phase = 0.0;
        self.env = 1.0;
        self.velocity = velocity;
        self.pitch_env = 1.0;
        self.lowpass = 0.0;
        match pad {
            Pad::Kick => {
                self.env_coef = ms(p.kick_decay.value());
                self.pitch_coef = ms(30.0);
            }
            Pad::Snare => {
                self.env_coef = ms(p.snare_decay.value());
                self.pitch_coef = ms(20.0);
            }
            Pad::Clap => {
                self.env_coef = ms(120.0);
                self.pitch_coef = ms(20.0);
                self.bursts = 3;
                self.burst_left = (0.012 * rate) as u32;
            }
            Pad::TomLow | Pad::TomHigh => {
                self.env_coef = ms(320.0);
                self.pitch_coef = ms(60.0);
            }
            Pad::Rim => {
                self.env_coef = ms(25.0);
                self.pitch_coef = ms(10.0);
            }
            Pad::ClosedHat | Pad::OpenHat => {
                self.env_coef = ms(p.hat_decay.value());
                self.pitch_coef = ms(10.0);
            }
        }
    }

    /// The pad's next sample, at `rate`, or 0 when it has rung out.
    fn next(&mut self, rate: f32, p: &KlDrumsParams) -> f32 {
        if !self.active {
            return 0.0;
        }
        let out = match self.pad {
            Pad::Kick => {
                let f = p.kick_pitch.value() * (1.0 + 2.5 * self.pitch_env);
                self.phase = (self.phase + f / rate).fract();
                let s = (self.phase * TAU).sin() * self.env;
                self.pitch_env *= self.pitch_coef;
                s
            }
            Pad::TomLow | Pad::TomHigh => {
                let base = match self.pad {
                    Pad::TomLow => 90.0,
                    _ => 140.0,
                };
                let f = base * (1.0 + 0.8 * self.pitch_env);
                self.phase = (self.phase + f / rate).fract();
                let s = (self.phase * TAU).sin() * self.env;
                self.pitch_env *= self.pitch_coef;
                s
            }
            Pad::Snare => {
                let tone = p.snare_tone.value() / 100.0;
                self.phase = (self.phase + 190.0 / rate).fract();
                let sine = (self.phase * TAU).sin();
                let noise = self.noise();
                let s = (sine * (1.0 - tone) + noise * tone) * self.env;
                s
            }
            Pad::ClosedHat | Pad::OpenHat => {
                // Noise above a one-pole low-pass: the highs only.
                let n = self.noise();
                self.lowpass += (n - self.lowpass) * 0.55;
                let high = n - self.lowpass;
                high * self.env * 0.7
            }
            Pad::Rim => {
                self.phase = (self.phase + 1700.0 / rate).fract();
                let sine = (self.phase * TAU).sin();
                (sine * 0.5 + self.noise() * 0.5) * self.env
            }
            Pad::Clap => {
                // Three quick bursts of noise, then a short tail.
                let n = self.noise();
                self.lowpass += (n - self.lowpass) * 0.35;
                let band = n - self.lowpass;
                if self.burst_left == 0 && self.bursts > 0 {
                    self.bursts -= 1;
                    self.burst_left = (0.011 * rate) as u32;
                    self.env = 1.0;
                } else {
                    self.burst_left = self.burst_left.saturating_sub(1);
                }
                band * self.env * 0.8
            }
        };
        self.env *= self.env_coef;
        if self.env < 1e-4 {
            self.active = false;
        }
        out * self.velocity
    }
}

/// The plugin.
pub struct KlDrums {
    params: Arc<KlDrumsParams>,
    sample_rate: f32,
    voices: [Voice; 8],
}

impl Default for KlDrums {
    fn default() -> Self {
        Self {
            params: Arc::new(KlDrumsParams::default()),
            sample_rate: 44100.0,
            voices: [Voice::idle(); 8],
        }
    }
}

impl Plugin for KlDrums {
    const NAME: &'static str = "KL Drums";
    const VENDOR: &'static str = "KL Studio";
    const URL: &'static str = "https://github.com/kaleedbg-cloud/KL-Studio";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        aux_input_ports: &[],
        aux_output_ports: &[],
        names: PortNames::const_default(),
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::None;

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
        self.voices = [Voice::idle(); 8];
        true
    }

    fn reset(&mut self) {
        self.voices = [Voice::idle(); 8];
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let samples = buffer.samples();
        let channels = buffer.as_slice();
        let rate = self.sample_rate.max(1.0);
        let mut next_event = context.next_event();
        for i in 0..samples {
            // The notes that come in at this sample start a voice.
            while let Some(event) = next_event {
                if event.timing() > i as u32 {
                    break;
                }
                if let NoteEvent::NoteOn { note, velocity, .. } = event {
                    if let Some(pad) = pad_of(note) {
                        // A pad one note plays again takes the oldest idle voice, else its own.
                        let at = match self.voices.iter().position(|v| v.pad == pad) {
                            Some(at) => at,
                            None => match self.voices.iter().position(|v| !v.active) {
                                Some(at) => at,
                                None => 0,
                            },
                        };
                        self.voices[at].trigger(pad, velocity.clamp(0.0, 1.0), rate, &self.params);
                    }
                }
                next_event = context.next_event();
            }

            let level = 10f32.powf(self.params.level.smoothed.next() / 20.0);
            let mut sum = 0.0f32;
            for voice in &mut self.voices {
                sum += voice.next(rate, &self.params);
            }
            let out = sum * level * 0.7;
            for channel in channels.iter_mut() {
                channel[i] = out;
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
        name: "808 kit",
        values: &[-6.0, 45.0, 600.0, 30.0, 120.0, 40.0],
    },
    Preset {
        name: "909 kit",
        values: &[-6.0, 55.0, 260.0, 60.0, 180.0, 60.0],
    },
    Preset {
        name: "Acoustic",
        values: &[-6.0, 60.0, 180.0, 45.0, 220.0, 80.0],
    },
    Preset {
        name: "Tight",
        values: &[-6.0, 65.0, 120.0, 70.0, 120.0, 30.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlDrumsParams::default();
    let fields = [
        &p.level,
        &p.kick_pitch,
        &p.kick_decay,
        &p.snare_tone,
        &p.snare_decay,
        &p.hat_decay,
    ];
    (PRESETS.iter())
        .map(|preset| {
            let values = (fields.iter().zip(preset.values.iter()))
                .map(|(param, &raw)| param.range().normalize(raw))
                .collect();
            (preset.name, values)
        })
        .collect()
}

impl ClapPlugin for KlDrums {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-drums";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Drums: 8-pad drum machine");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Drum,
        ClapFeature::DrumMachine,
        ClapFeature::Synthesizer,
    ];
}

os_plugkit::linked_clap_entry!(KlDrums);
