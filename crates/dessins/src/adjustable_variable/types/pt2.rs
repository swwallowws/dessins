use crate::{
    adjustable_variable::{AdjustableVariable, UpdateVariableParams},
    animation::{Animation, AnimationVariant},
    mic::{MicSource, PresetStep},
    shapes::NP,
    ui::add_float_position,
};
use bevy::reflect::Reflect;
use nannou::prelude::*;

use super::Context;

#[derive(Clone, Debug, PartialEq, Reflect)]
pub struct Pt2 {
    value: Point2,
    animation: Pt2Animation,
}

#[derive(Clone, Debug, PartialEq, Reflect)]
pub struct Pt2Animation {
    x: Option<Animation>,
    y: Option<Animation>,
}

impl Pt2 {
    pub fn new(value: Point) -> Self {
        Self {
            value,
            animation: Pt2Animation { x: None, y: None },
        }
    }

    pub fn get_value(&self) -> Point2 {
        self.value
    }

    pub fn set_value(&mut self, value: Point2) {
        self.value = value;
    }

    /// A drawing's ready-made mic preset on y. Start: the point moves up (or down, near the
    /// top) with the microphone by `share` of the canvas, from where it is in silence; left
    /// alone when y already animates. Stop: back where it rested. Returns whether it acted.
    pub fn mic_preset_y(&mut self, step: PresetStep, source: MicSource, share: f32) -> bool {
        match step {
            PresetStep::Start(time) => {
                if self.animation.y.is_some() {
                    return false;
                }
                let edge = NP as f32;
                let span = share * 2.0 * edge;
                let y = self.value.y;
                let loudest = if y + span <= edge { y + span } else { (y - span).max(-edge) };
                self.animation.y = Some(Animation::mic_preset(time, source, y, loudest));
                true
            }
            PresetStep::Stop => match self.animation.y.as_ref().and_then(Animation::mic_preset_rest) {
                Some(rest) => {
                    self.value.y = rest;
                    self.animation.y = None;
                    true
                }
                None => false,
            },
        }
    }
}

impl AdjustableVariable for Pt2 {
    fn update(&mut self, params: UpdateVariableParams) -> bool {
        let UpdateVariableParams {
            ui,
            osc_ctx,
            name,
            time,
        } = params;
        let name_x = format!("{}.x", name);
        let name_y = format!("{}.y", name);

        let x_changed = update(
            &mut self.value.x,
            ui,
            osc_ctx,
            &name_x,
            time,
            &mut self.animation.x,
        );
        let y_changed = update(
            &mut self.value.y,
            ui,
            osc_ctx,
            &name_y,
            time,
            &mut self.animation.y,
        );

        x_changed | y_changed
    }
}

fn toggle_animation(value: f32, animation: &mut Option<Animation>, time: Time<Virtual>) {
    *animation = match animation {
        Some(_) => None,
        None => {
            let animation = Animation::new(
                time,
                AnimationVariant::new_sin(value, 0.1, -(NP as f32), NP as f32),
            );
            Some(animation)
        }
    }
}

fn update(
    value: &mut f32,
    ui: &mut egui::Ui,
    osc_ctx: &Context,
    name: &str,
    time: Time<Virtual>,
    animation: &mut Option<Animation>,
) -> bool {
    let mut animate_ = animation.is_some();
    let initial_animate = animate_;

    // add slider
    ui.label(name);
    let mut changed = add_float_position(ui, osc_ctx, value);

    // add animate checkbox
    ui.checkbox(&mut animate_, "animate");

    if let Some(ref mut animation) = animation {
        // animate and...
        *value = animation.calculate(time, osc_ctx);

        // ... add animation params UI elements
        animation.update_ui(ui, name, time, osc_ctx);
        changed |= true
    }

    // maybe toggle animate
    if animate_ != initial_animate {
        toggle_animation(*value, animation, time);
    }

    changed
}
