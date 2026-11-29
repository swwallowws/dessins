use basic_waveform::BasicWaveform;
use bevy::reflect::Reflect;
use nannou::prelude::*;
use std::collections::HashMap;

mod basic_waveform;

#[derive(Clone, Debug, PartialEq, Reflect)]
pub struct Animation {
    start_time: f64,
    variant: AnimationVariant,
    values: HashMap<String, f32>,
}

#[derive(Clone, Debug, PartialEq, Reflect)]
pub enum AnimationVariant {
    BasicWaveform(BasicWaveform),
    Perlin(PerlinNoise),
    Brownian(BrownianMotion),
    Damped(DampedOscillation),
}

#[derive(Clone, Debug, PartialEq, Reflect)]
pub struct PerlinNoise {}
#[derive(Clone, Debug, PartialEq, Reflect)]
pub struct BrownianMotion {}
#[derive(Clone, Debug, PartialEq, Reflect)]
pub struct DampedOscillation {}

impl Animation {
    pub fn new(time: Time<Virtual>, variant: AnimationVariant) -> Self {
        let start_time = time.elapsed_secs_f64();

        let values = match variant {
            AnimationVariant::BasicWaveform(ref wf) => wf.values_map(),
            _ => todo!("only basic waveform supported for now"),
        };

        Animation {
            start_time,
            variant,
            values,
        }
    }

    fn elapsed(&self, time: Time<Virtual>) -> f64 {
        time.elapsed_secs_f64() - self.start_time
    }

    pub fn calculate(&self, time: Time<Virtual>) -> f32 {
        match &self.variant {
            AnimationVariant::BasicWaveform(wf) => wf.value_at(self.elapsed(time)),
            _ => todo!("only basic waveform supported for now"),
        }
    }

    /// Switches to another curve that carries on from the current value.
    pub fn set_curve(&mut self, curve: basic_waveform::Variant, time: Time<Virtual>) {
        let value = self.calculate(time);
        self.variant = AnimationVariant::BasicWaveform(BasicWaveform::new_from_values(
            curve,
            value,
            &self.values,
        ));
        self.start_time = time.elapsed_secs_f64();
    }

    pub fn update_ui(&mut self, ui: &mut egui::Ui, id: &str, time: Time<Virtual>) {
        let current = match &self.variant {
            AnimationVariant::BasicWaveform(wf) => wf.variant(),
            _ => todo!("only basic waveform supported for now"),
        };

        let mut chosen = current;
        ui.push_id(id, |ui| {
            egui::ComboBox::from_label("animation curve")
                .selected_text(self.variant.name())
                .show_ui(ui, |ui| {
                    for curve in basic_waveform::Variant::ALL {
                        ui.selectable_value(&mut chosen, curve, curve.name());
                    }
                })
        });

        if chosen != current {
            self.set_curve(chosen, time);
        }

        let elapsed = self.elapsed(time);
        match self.variant {
            AnimationVariant::BasicWaveform(ref mut wf) => {
                wf.update_ui(ui, &mut self.values, elapsed)
            }
            _ => todo!("only basic waveform supported for now"),
        }
    }
}

impl AnimationVariant {
    pub fn new_sin(start_value: f32, frequency: f32, min: f32, max: f32) -> Self {
        AnimationVariant::BasicWaveform(BasicWaveform::new(
            basic_waveform::Variant::Sin,
            start_value,
            frequency,
            min,
            max,
        ))
    }

    pub fn name(&self) -> String {
        match self {
            Self::BasicWaveform(wf) => wf.name(),
            _ => todo!("only basic waveform supported for now"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{basic_waveform::Variant, *};
    use std::time::{Duration, Instant};

    const MIN: f32 = -480.0;
    const MAX: f32 = 480.0;

    // A clock at `secs` whose last frame took 1/60 s, as in the running app (a single
    // advance_by would make the whole span one frame).
    fn time_at(secs: f64) -> Time<Virtual> {
        let frame = 1.0 / 60.0;
        let mut time = Time::<Virtual>::default();
        time.advance_by(Duration::from_secs_f64(secs - frame));
        time.advance_by(Duration::from_secs_f64(frame));
        time
    }

    fn animation(curve: Variant, start_value: f32, time: Time<Virtual>) -> Animation {
        Animation::new(
            time,
            AnimationVariant::BasicWaveform(BasicWaveform::new(curve, start_value, 0.1, MIN, MAX)),
        )
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-2
    }

    #[test]
    fn animation_starts_at_the_value_it_was_turned_on_at() {
        let now = time_at(10.0);
        for start in [MIN, -300.0, 0.0, 120.0, MAX] {
            let value = Animation::new(now, AnimationVariant::new_sin(start, 0.1, MIN, MAX))
                .calculate(now);
            assert!(close(value, start), "sin turned on at {start} starts at {value}");
        }
        for curve in [Variant::Sawtooth, Variant::Triangle] {
            for start in [-300.0, 0.0, 120.0] {
                let value = animation(curve, start, now).calculate(now);
                assert!(close(value, start), "{curve:?} turned on at {start} starts at {value}");
            }
        }
    }

    #[test]
    fn every_curve_stays_within_its_range() {
        let start = time_at(1.0);
        for curve in Variant::ALL {
            let animation = animation(curve, 37.0, start);
            for frame in 0..2000 {
                let value = animation.calculate(time_at(1.0 + frame as f64 / 60.0));
                assert!(
                    (MIN - 1e-3..=MAX + 1e-3).contains(&value),
                    "{curve:?} reached {value} at frame {frame}"
                );
            }
        }
    }

    #[test]
    fn triangle_is_a_triangle() {
        // a triangle rises in a straight line: a quarter of a period after its middle it peaks
        let start = time_at(1.0);
        let animation = animation(Variant::Triangle, 0.0, start);
        let quarter = 2.5; // a quarter of a 0.1 Hz period, in seconds
        for step in 0..=10 {
            let t = quarter * step as f64 / 10.0;
            let expected = MAX * step as f32 / 10.0;
            let value = animation.calculate(time_at(1.0 + t));
            assert!(close(value, expected), "at {t}s the triangle is at {value}, not {expected}");
        }
    }

    #[test]
    fn working_out_a_value_takes_no_longer_after_a_long_run() {
        let animation = Animation::new(time_at(1.0), AnimationVariant::new_sin(0.0, 0.1, MIN, MAX));
        let late = time_at(1.0 + 100_000.0);
        let began = Instant::now();
        for _ in 0..100 {
            animation.calculate(late);
        }
        assert!(began.elapsed() < Duration::from_secs(1), "took {:?}", began.elapsed());
    }

    #[test]
    fn switching_curve_carries_on_from_the_current_value() {
        let mut animation = animation(Variant::Sin, 100.0, time_at(1.0));
        let now = time_at(4.3);
        let before = animation.calculate(now);
        for curve in [Variant::Triangle, Variant::Sawtooth, Variant::Sin] {
            animation.set_curve(curve, now);
            let after = animation.calculate(now);
            assert!(close(before, after), "switching to {curve:?} jumped {before} -> {after}");
        }
    }

    #[test]
    fn changing_frequency_carries_on_from_the_current_value() {
        let mut waveform = BasicWaveform::new(Variant::Sin, 100.0, 0.1, MIN, MAX);
        let elapsed = 7.3;
        let before = waveform.value_at(elapsed);
        waveform.set_frequency(0.73, elapsed);
        let after = waveform.value_at(elapsed);
        assert!(close(before, after), "changing frequency jumped {before} -> {after}");
    }
}
