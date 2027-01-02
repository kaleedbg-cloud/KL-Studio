//! KL Vibrato: KL Studio's own vibrato — the signal read from a short delay line whose length a sine LFO moves, so
//! the pitch wobbles; a phase between the channels gives it stereo.

use std::f32::consts::TAU;
use std::sync::Arc;

use nih_plug::prelude::*;

/// The vibrato's parameters.
#[derive(Params)]
pub struct KlVibratoParams {
    /// The LFO's rate, in Hz.
    #[id = "rate"]
    pub rate: FloatParam,
    /// How far the delay moves, in milliseconds (the depth of the pitch wobble).
    #[id = "depth"]
    pub depth: FloatParam,
    /// The right channel's lead, in degrees.
    #[id = "phase"]
    pub phase: FloatParam,
    /// Dry/wet, in percent.
    #[id = "mix"]
    pub mix: FloatParam,
}

impl Default for KlVibratoParams {
    fn default() -> Self {
        Self {
            rate: FloatParam::new(
                "Rate",
                5.0,
                FloatRange::Skewed {
                    min: 0.1,
                    max: 15.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            depth: FloatParam::new(
                "Depth",
                3.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 10.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(2)),
            phase: FloatParam::new(
                "Stereo phase",
                90.0,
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
pub struct KlVibrato {
    params: Arc<KlVibratoParams>,
    sample_rate: f32,
    /// The delay lines, per channel, and where the next sample goes.
    lines: [Vec<f32>; 2],
    write: usize,
    /// The LFO's phase, 0..1.
    phase: f32,
    made: bool,
}

impl Plugin for KlVibrato {
    const NAME: &'static str = "KL Vibrato";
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
        // Room for 10 ms of delay plus the interpolation's sample.
        let len = (0.012 * self.sample_rate) as usize + 4;
        self.lines = [vec![0.0; len], vec![0.0; len]];
        self.write = 0;
        self.phase = 0.0;
        self.made = true;
        true
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.fill(0.0);
        }
        self.write = 0;
        self.phase = 0.0;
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
        for i in 0..samples {
            let freq = self.params.rate.smoothed.next().max(0.01);
            let depth = self.params.depth.smoothed.next().max(0.0) * 0.001 * rate;
            let offset = self.params.phase.smoothed.next() / 360.0;
            let mix = self.params.mix.smoothed.next() / 100.0;

            self.phase = (self.phase + freq / rate).fract();
            for (c, channel) in channels.iter_mut().enumerate() {
                let line = &mut self.lines[c];
                line[self.write] = channel[i];
                // The delay the LFO asks for: between 0 and `depth` samples, interpolated.
                let angle = (self.phase + offset * c as f32) * TAU;
                let delay = depth * (0.5 + 0.5 * angle.sin());
                let at = (self.write as f32 + len as f32 - delay) % len as f32;
                let low = at.floor() as usize % len;
                let high = (low + 1) % len;
                let frac = at - at.floor();
                let wet = line[low] * (1.0 - frac) + line[high] * frac;
                let dry = channel[i];
                channel[i] = dry + (wet - dry) * mix;
            }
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
        name: "Gentle",
        values: &[5.0, 1.5, 90.0, 100.0],
    },
    Preset {
        name: "Wide",
        values: &[4.0, 4.0, 180.0, 100.0],
    },
    Preset {
        name: "Fast",
        values: &[8.0, 2.5, 0.0, 100.0],
    },
    Preset {
        name: "Seasick",
        values: &[1.5, 8.0, 120.0, 100.0],
    },
];

/// The factory presets as the host takes them: normalized 0..1 values in the plugin's parameter order (the module's
/// `params`, after `Enable`), which the app writes into a module to load the preset.
pub fn preset_values() -> Vec<(&'static str, Vec<f32>)> {
    let p = KlVibratoParams::default();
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

impl ClapPlugin for KlVibrato {
    const CLAP_ID: &'static str = "com.kaleed.klstudio.kl-vibrato";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("KL Vibrato: vibrato with stereo phase");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::PitchShifter,
        ClapFeature::Mixing,
    ];
}

os_plugkit::linked_clap_entry!(KlVibrato);
