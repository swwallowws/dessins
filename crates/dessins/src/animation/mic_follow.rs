use crate::{
    adjustable_variable::types::Context,
    mic::{MicSource, LISTENING_KEY},
    ui::add_numeric,
};
use bevy::reflect::Reflect;
use nannou::prelude::*;
use std::collections::HashMap;

/// A variable that follows a sound value from the microphone: silence is the bottom of its
/// range, the loudest is the top.
#[derive(Clone, Debug, PartialEq, Reflect)]
pub struct MicFollow {
    source: MicSource,
    sensitivity: f32,
    min: f32,
    max: f32,
    // set by a drawing's ready-made mic preset, which undoes itself when listening stops;
    // a mic curve the user picked stays
    preset: bool,
}

impl MicFollow {
    /// Keeps the sensitivity last set on this slider, so switching sound values doesn't reset it.
    pub fn new(source: MicSource, values: &HashMap<String, f32>) -> Self {
        Self {
            source,
            sensitivity: *values.get("sensitivity").unwrap_or(&1.0),
            min: *values.get("min").unwrap_or(&0.0),
            max: *values.get("max").unwrap_or(&1.0),
            preset: false,
        }
    }

    /// A drawing's ready-made preset: follows `source` from `rest` (silence) to `loudest`.
    pub fn preset(source: MicSource, rest: f32, loudest: f32) -> Self {
        Self {
            source,
            sensitivity: 1.0,
            min: rest,
            max: loudest,
            preset: true,
        }
    }

    /// Where a preset rests in silence; None for a mic curve the user picked.
    pub fn preset_rest(&self) -> Option<f32> {
        self.preset.then_some(self.min)
    }

    pub fn source(&self) -> MicSource {
        self.source
    }

    /// While the microphone is off the value rests at the bottom of the range.
    pub fn value(&self, ctx: &Context) -> f32 {
        let sound = ctx.get(self.source.key()).copied().unwrap_or(0.0);
        self.min + (sound * self.sensitivity).clamp(0.0, 1.0) * (self.max - self.min)
    }

    pub(crate) fn update_ui(
        &mut self,
        ui: &mut egui::Ui,
        values: &mut HashMap<String, f32>,
        ctx: &Context,
    ) {
        add_numeric(
            ui,
            &Context::new(Default::default()),
            "sensitivity",
            &mut self.sensitivity,
            0.1..=5.0,
        );
        values.insert("sensitivity".to_string(), self.sensitivity);

        // always one line, so turning the microphone on or off moves nothing below
        let listening = ctx.get(LISTENING_KEY).is_some_and(|on| *on > 0.5);
        let hint = if listening {
            "following the microphone"
        } else {
            "turn on the microphone above to follow it"
        };
        ui.add(egui::Label::new(hint).truncate());
    }
}
