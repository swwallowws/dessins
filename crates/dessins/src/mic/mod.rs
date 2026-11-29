//! Microphone input: the Microphone section of the side panel, and the sound values it adds to
//! the context next to the OSC ones (mic_level, mic_bass, …).

use crate::adjustable_variable::types::Context;
use analysis::{Analyzer, Features};
use auto_level::AutoLevel;
use bevy::reflect::Reflect;
use nannou::prelude::*;

pub mod analysis;
mod auto_level;

#[cfg(not(target_arch = "wasm32"))]
mod desktop;
#[cfg(not(target_arch = "wasm32"))]
use desktop as platform;

#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
use web as platform;

/// A drawing's ready-made mic preset either starts (listening began) or undoes itself
/// (listening stopped).
#[derive(Clone, Copy)]
pub enum PresetStep {
    Start(Time<Virtual>),
    Stop,
}

/// What a platform input is doing.
pub enum Status {
    Starting,
    Listening,
    Failed(String),
}

/// One analysis frame from a platform input.
pub struct Frame {
    /// One value per bin from 0 Hz to half the sample rate, in dB.
    pub spectrum_db: Vec<f32>,
    /// The frame's samples, -1 to 1.
    pub samples: Vec<f32>,
    pub sample_rate: f32,
}

/// A sound value a slider can follow or an expression can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Reflect)]
pub enum MicSource {
    Level,
    Bass,
    Mid,
    High,
    Brightness,
    Onset,
}

impl MicSource {
    pub const ALL: [MicSource; 6] = [
        MicSource::Level,
        MicSource::Bass,
        MicSource::Mid,
        MicSource::High,
        MicSource::Brightness,
        MicSource::Onset,
    ];

    /// The variable's name in the context and in expressions.
    pub fn key(&self) -> &'static str {
        match self {
            MicSource::Level => "mic_level",
            MicSource::Bass => "mic_bass",
            MicSource::Mid => "mic_mid",
            MicSource::High => "mic_high",
            MicSource::Brightness => "mic_brightness",
            MicSource::Onset => "mic_onset",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            MicSource::Level => "mic level",
            MicSource::Bass => "mic bass",
            MicSource::Mid => "mic mid",
            MicSource::High => "mic high",
            MicSource::Brightness => "mic brightness",
            MicSource::Onset => "mic onsets",
        }
    }

    fn read(&self, features: &Features) -> f32 {
        match self {
            MicSource::Level => features.level,
            MicSource::Bass => features.bass,
            MicSource::Mid => features.mid,
            MicSource::High => features.high,
            MicSource::Brightness => features.brightness,
            MicSource::Onset => features.onset,
        }
    }
}

/// In the context, 1 while the microphone is listening and 0 otherwise.
pub const LISTENING_KEY: &str = "mic_listening";

/// About 3 s of frames whose samples are all exactly 0. A real microphone always has some
/// noise: that much pure silence is a refused permission (macOS then hands over zeros).
const SILENT_FRAMES_BEFORE_HINT: u32 = 180;

pub struct Mic {
    input: Option<platform::Input>,
    analyzer: Analyzer,
    features: Features,
    sensitivity: f32,
    error: Option<String>,
    silent_frames: u32,
    // scale the values to the sound actually heard (on by default: the raw values barely move
    // for ordinary speech)
    auto: bool,
    auto_level: AutoLevel,
}

impl Default for Mic {
    fn default() -> Self {
        Self {
            input: None,
            analyzer: Analyzer::default(),
            features: Features::default(),
            sensitivity: 1.0,
            error: None,
            silent_frames: 0,
            auto: true,
            auto_level: AutoLevel::default(),
        }
    }
}

impl Mic {
    /// Draws the Microphone section and returns the sound values (all 0 while off).
    pub fn update(&mut self, ui: &mut egui::Ui) -> Context {
        ui.label("microphone");

        let on = self.input.is_some();
        // the button says what pressing it will do
        let label = if on { "stop listening" } else { "listen to the microphone" };
        // fixed width, so the panel holds still when the label changes
        if ui.add_sized([180.0, 20.0], egui::Button::new(label)).clicked() {
            if on {
                self.stop();
            } else {
                self.start();
            }
        }

        let status = self.poll();
        // one line under the button saying what the microphone is doing; a long error is cut
        // to that line (hover shows it all) so nothing below moves
        let text = match &status {
            Some(Status::Starting) => "asking for the microphone",
            Some(Status::Listening) if self.silent_frames >= SILENT_FRAMES_BEFORE_HINT => {
                "no sound: check the microphone permission"
            }
            Some(Status::Listening) => "listening",
            Some(Status::Failed(_)) | None => match &self.error {
                Some(error) => error.as_str(),
                None => "off",
            },
        };
        ui.add(egui::Label::new(text).truncate());

        let listening = matches!(status, Some(Status::Listening));

        // every sound value as a bar, always there (empty while off) so nothing moves
        egui::Grid::new("mic values").num_columns(2).show(ui, |ui| {
            for source in MicSource::ALL {
                let value = if listening { self.scaled(source) } else { 0.0 };
                ui.label(source.name());
                ui.add(egui::ProgressBar::new(value).desired_width(110.0));
                ui.end_row();
            }
        });

        ui.checkbox(&mut self.auto, "auto level")
            .on_hover_text("scale the values to the sound heard, so quiet speech moves sliders as far as loud music");

        ui.label("sensitivity");
        ui.add(egui::Slider::new(&mut self.sensitivity, 0.1..=5.0).suffix("×"));

        self.context(listening)
    }

    /// The sound values, always there so an expression using them always evaluates: 0 while
    /// the microphone is off, which also lets everything that followed it settle.
    fn context(&self, listening: bool) -> Context {
        let mut values: Vec<(String, f32)> = MicSource::ALL
            .iter()
            .map(|source| {
                let value = if listening { self.scaled(*source) } else { 0.0 };
                (source.key().to_string(), value)
            })
            .collect();
        values.push((LISTENING_KEY.to_string(), if listening { 1.0 } else { 0.0 }));
        Context::new(&values)
    }

    fn scaled(&self, source: MicSource) -> f32 {
        (source.read(&self.features) * self.sensitivity).min(1.0)
    }

    fn start(&mut self) {
        self.error = None;
        self.analyzer = Analyzer::default();
        self.auto_level = AutoLevel::default();
        self.features = Features::default();
        self.silent_frames = 0;
        match platform::Input::start() {
            Ok(input) => self.input = Some(input),
            Err(error) => self.error = Some(error),
        }
    }

    fn stop(&mut self) {
        // dropping the input releases the microphone
        self.input = None;
        self.features = Features::default();
    }

    #[cfg(test)]
    fn hearing(features: Features) -> Self {
        Self {
            features,
            ..Self::default()
        }
    }

    /// Reads what arrived since the last frame. None when off.
    fn poll(&mut self) -> Option<Status> {
        let input = self.input.as_mut()?;
        let status = input.status();
        match &status {
            Status::Failed(error) => {
                self.error = Some(error.clone());
                self.stop();
                return None;
            }
            Status::Listening => {
                if let Some(frame) = input.read() {
                    if frame.samples.iter().all(|s| *s == 0.0) {
                        self.silent_frames = self.silent_frames.saturating_add(1);
                    } else {
                        self.silent_frames = 0;
                    }
                    let raw =
                        self.analyzer
                            .analyze(&frame.spectrum_db, &frame.samples, frame.sample_rate);
                    // the auto level keeps learning while off, so turning it on is immediate
                    let leveled = self.auto_level.apply(raw);
                    self.features = if self.auto { leveled } else { raw };
                }
            }
            Status::Starting => {}
        }
        Some(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn while_off_every_sound_value_is_there_and_reads_0() {
        let mic = Mic::hearing(Features {
            level: 0.9,
            bass: 0.8,
            ..Features::default()
        });
        let off = mic.context(false);
        for source in MicSource::ALL {
            assert_eq!(off.get(source.key()), Some(&0.0), "{source:?}");
        }
        assert_eq!(off.get(LISTENING_KEY), Some(&0.0));

        let on = mic.context(true);
        assert_eq!(on.get(MicSource::Level.key()), Some(&0.9));
        assert_eq!(on.get(LISTENING_KEY), Some(&1.0));
    }

    #[test]
    fn sensitivity_scales_up_to_the_top() {
        let mut mic = Mic::hearing(Features {
            bass: 0.4,
            ..Features::default()
        });
        mic.sensitivity = 2.0;
        assert_eq!(mic.scaled(MicSource::Bass), 0.8);
        mic.sensitivity = 5.0;
        assert_eq!(mic.scaled(MicSource::Bass), 1.0);
    }
}
