use crate::{adjustable_variable::types::Context, ui::add_numeric};
use bevy::reflect::Reflect;
use nannou::prelude::*;
use std::collections::HashMap;

/// A periodic curve between `min` and `max`, worked out directly from the time since the
/// animation started. `phase` is in cycles: it is where on its period the curve starts.
#[derive(Clone, Debug, PartialEq, Reflect)]
pub struct BasicWaveform {
    variant: Variant,
    frequency: f32,
    min: f32,
    max: f32,
    phase: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
pub enum Variant {
    Sin,
    Sawtooth,
    Square,
    Triangle,
}

impl Variant {
    pub const ALL: [Variant; 4] = [
        Variant::Sin,
        Variant::Sawtooth,
        Variant::Square,
        Variant::Triangle,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Variant::Sin => "sin",
            Variant::Sawtooth => "sawtooth",
            Variant::Square => "square",
            Variant::Triangle => "triangle",
        }
    }

    /// The curve's shape at `cycles` into its period, between -1 and 1.
    fn shape(&self, cycles: f64) -> f32 {
        let cycles = cycles.rem_euclid(1.0);
        let value = match self {
            Variant::Sin => (TAU_F64 * cycles).sin(),
            Variant::Sawtooth => 2.0 * cycles - 1.0,
            Variant::Square => {
                if cycles < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Variant::Triangle => (TAU_F64 * cycles).sin().asin() * 2.0 / PI_F64,
        };
        value as f32
    }

    /// Where in its period (in cycles) the curve's shape is `shape` (between -1 and 1).
    fn phase_for(&self, shape: f32) -> f32 {
        match self {
            Variant::Sin => shape.asin() / TAU,
            Variant::Sawtooth => (shape + 1.0) / 2.0,
            Variant::Square => {
                if shape >= 0.0 {
                    0.0
                } else {
                    0.5
                }
            }
            Variant::Triangle => shape / 4.0,
        }
    }
}

impl BasicWaveform {
    /// A curve that starts at `start_value` (a square curve starts at the nearer of its two
    /// levels).
    pub fn new(variant: Variant, start_value: f32, frequency: f32, min: f32, max: f32) -> Self {
        let mut waveform = Self {
            variant,
            frequency,
            min,
            max,
            phase: 0.0,
        };

        let range = max - min;
        if range > 0.0 {
            let shape = (2.0 * (start_value - min) / range - 1.0).clamp(-1.0, 1.0);
            waveform.phase = variant.phase_for(shape);
        }

        waveform
    }

    pub fn new_from_values(
        variant: Variant,
        start_value: f32,
        values: &HashMap<String, f32>,
    ) -> Self {
        let frequency = values.get("frequency").unwrap_or(&0.1);
        let min = values.get("min").unwrap_or(&0.0);
        let max = values.get("max").unwrap_or(&1.0);
        Self::new(variant, start_value, *frequency, *min, *max)
    }

    pub fn variant(&self) -> Variant {
        self.variant
    }

    /// The value `elapsed` seconds after the animation started.
    pub fn value_at(&self, elapsed: f64) -> f32 {
        let cycles = self.frequency as f64 * elapsed + self.phase as f64;
        let amplitude = (self.max - self.min) / 2.0;
        self.min + amplitude * (1.0 + self.variant.shape(cycles))
    }

    /// Changes the frequency without making the value jump: the phase moves so the curve is
    /// where it was `elapsed` seconds in.
    pub fn set_frequency(&mut self, frequency: f32, elapsed: f64) {
        let shift = (self.frequency as f64 - frequency as f64) * elapsed;
        self.phase = (self.phase as f64 + shift).rem_euclid(1.0) as f32;
        self.frequency = frequency;
    }

    pub(crate) fn update_ui(
        &mut self,
        ui: &mut egui::Ui,
        values: &mut HashMap<String, f32>,
        elapsed: f64,
    ) {
        let mut frequency = self.frequency;
        let changed = add_numeric(
            ui,
            &Context::new(Default::default()),
            "frequency",
            &mut frequency,
            0.0..=1.0,
        );
        if changed {
            self.set_frequency(frequency, elapsed);
        }
        values.insert("frequency".to_string(), self.frequency);
    }

    pub(crate) fn values_map(&self) -> HashMap<String, f32> {
        HashMap::from([
            ("frequency".to_string(), self.frequency),
            ("min".to_string(), self.min),
            ("max".to_string(), self.max),
        ])
    }

    pub(crate) fn name(&self) -> String {
        self.variant.name().to_string()
    }
}

const TAU_F64: f64 = std::f64::consts::TAU;
const PI_F64: f64 = std::f64::consts::PI;
