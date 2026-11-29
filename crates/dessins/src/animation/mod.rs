use crate::{adjustable_variable::types::Context, mic::MicSource};
use basic_waveform::BasicWaveform;
use bevy::reflect::Reflect;
use mic_follow::MicFollow;
use nannou::prelude::*;
use std::collections::HashMap;

mod basic_waveform;
mod mic_follow;

#[derive(Clone, Debug, PartialEq, Reflect)]
pub struct Animation {
    start_time: f64,
    variant: AnimationVariant,
    values: HashMap<String, f32>,
}

#[derive(Clone, Debug, PartialEq, Reflect)]
pub enum AnimationVariant {
    BasicWaveform(BasicWaveform),
    Mic(MicFollow),
    Perlin(PerlinNoise),
    Brownian(BrownianMotion),
    Damped(DampedOscillation),
}

/// A choice in the curve menu: a wave, or a sound value from the microphone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Wave(basic_waveform::Variant),
    Mic(MicSource),
}

impl Curve {
    fn all() -> impl Iterator<Item = Curve> {
        basic_waveform::Variant::ALL
            .into_iter()
            .map(Curve::Wave)
            .chain(MicSource::ALL.into_iter().map(Curve::Mic))
    }

    fn name(&self) -> &'static str {
        match self {
            Curve::Wave(variant) => variant.name(),
            Curve::Mic(source) => source.name(),
        }
    }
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

    /// A drawing's ready-made mic preset: follows the microphone from `rest` in silence to
    /// `loudest`, and undoes itself when listening stops.
    pub fn mic_preset(time: Time<Virtual>, source: MicSource, rest: f32, loudest: f32) -> Self {
        Animation {
            start_time: time.elapsed_secs_f64(),
            variant: AnimationVariant::Mic(MicFollow::preset(source, rest, loudest)),
            values: HashMap::from([
                ("frequency".to_string(), 0.1),
                ("min".to_string(), rest.min(loudest)),
                ("max".to_string(), rest.max(loudest)),
            ]),
        }
    }

    pub fn follows_mic(&self) -> bool {
        matches!(self.variant, AnimationVariant::Mic(_))
    }

    /// Where a ready-made mic preset rests; None for anything the user set up.
    pub fn mic_preset_rest(&self) -> Option<f32> {
        match &self.variant {
            AnimationVariant::Mic(follow) => follow.preset_rest(),
            _ => None,
        }
    }

    fn elapsed(&self, time: Time<Virtual>) -> f64 {
        time.elapsed_secs_f64() - self.start_time
    }

    /// The value now. `ctx` holds the OSC and microphone values a mic curve follows.
    pub fn calculate(&self, time: Time<Virtual>, ctx: &Context) -> f32 {
        match &self.variant {
            AnimationVariant::BasicWaveform(wf) => wf.value_at(self.elapsed(time)),
            AnimationVariant::Mic(follow) => follow.value(ctx),
            _ => todo!("only basic waveform and mic supported for now"),
        }
    }

    fn curve(&self) -> Curve {
        match &self.variant {
            AnimationVariant::BasicWaveform(wf) => Curve::Wave(wf.variant()),
            AnimationVariant::Mic(follow) => Curve::Mic(follow.source()),
            _ => todo!("only basic waveform and mic supported for now"),
        }
    }

    /// Switches to another curve. A wave carries on from the current value; a mic curve
    /// follows the sound from the next frame.
    pub fn set_curve(&mut self, curve: Curve, time: Time<Virtual>, ctx: &Context) {
        let value = self.calculate(time, ctx);
        self.variant = match curve {
            Curve::Wave(variant) => AnimationVariant::BasicWaveform(
                BasicWaveform::new_from_values(variant, value, &self.values),
            ),
            Curve::Mic(source) => AnimationVariant::Mic(MicFollow::new(source, &self.values)),
        };
        self.start_time = time.elapsed_secs_f64();
    }

    pub fn update_ui(&mut self, ui: &mut egui::Ui, id: &str, time: Time<Virtual>, ctx: &Context) {
        let current = self.curve();

        let mut chosen = current;
        ui.push_id(id, |ui| {
            egui::ComboBox::from_label("animation curve")
                .selected_text(current.name())
                .show_ui(ui, |ui| {
                    for curve in Curve::all() {
                        ui.selectable_value(&mut chosen, curve, curve.name());
                    }
                })
        });

        if chosen != current {
            self.set_curve(chosen, time, ctx);
        }

        let elapsed = self.elapsed(time);
        match self.variant {
            AnimationVariant::BasicWaveform(ref mut wf) => {
                wf.update_ui(ui, &mut self.values, elapsed)
            }
            AnimationVariant::Mic(ref mut follow) => follow.update_ui(ui, &mut self.values, ctx),
            _ => todo!("only basic waveform and mic supported for now"),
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
            Self::Mic(follow) => follow.source().name().to_string(),
            _ => todo!("only basic waveform and mic supported for now"),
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

    // no OSC values and the microphone off
    fn quiet() -> Context {
        Context::new(&[])
    }

    fn hearing(source: MicSource, value: f32) -> Context {
        Context::new(&[(source.key().to_string(), value)])
    }

    #[test]
    fn animation_starts_at_the_value_it_was_turned_on_at() {
        let now = time_at(10.0);
        for start in [MIN, -300.0, 0.0, 120.0, MAX] {
            let value = Animation::new(now, AnimationVariant::new_sin(start, 0.1, MIN, MAX))
                .calculate(now, &quiet());
            assert!(close(value, start), "sin turned on at {start} starts at {value}");
        }
        for curve in [Variant::Sawtooth, Variant::Triangle] {
            for start in [-300.0, 0.0, 120.0] {
                let value = animation(curve, start, now).calculate(now, &quiet());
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
                let value = animation.calculate(time_at(1.0 + frame as f64 / 60.0), &quiet());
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
            let value = animation.calculate(time_at(1.0 + t), &quiet());
            assert!(close(value, expected), "at {t}s the triangle is at {value}, not {expected}");
        }
    }

    #[test]
    fn working_out_a_value_takes_no_longer_after_a_long_run() {
        let animation = Animation::new(time_at(1.0), AnimationVariant::new_sin(0.0, 0.1, MIN, MAX));
        let late = time_at(1.0 + 100_000.0);
        let began = Instant::now();
        for _ in 0..100 {
            animation.calculate(late, &quiet());
        }
        assert!(began.elapsed() < Duration::from_secs(1), "took {:?}", began.elapsed());
    }

    #[test]
    fn switching_curve_carries_on_from_the_current_value() {
        let mut animation = animation(Variant::Sin, 100.0, time_at(1.0));
        let now = time_at(4.3);
        let before = animation.calculate(now, &quiet());
        for curve in [Variant::Triangle, Variant::Sawtooth, Variant::Sin] {
            animation.set_curve(Curve::Wave(curve), now, &quiet());
            let after = animation.calculate(now, &quiet());
            assert!(close(before, after), "switching to {curve:?} jumped {before} -> {after}");
        }
    }

    #[test]
    fn a_mic_curve_spans_the_range_from_silence_to_loudest() {
        let now = time_at(1.0);
        let mut animation = animation(Variant::Sin, 0.0, now);
        animation.set_curve(Curve::Mic(MicSource::Bass), now, &quiet());

        assert!(close(animation.calculate(now, &hearing(MicSource::Bass, 0.0)), MIN));
        assert!(close(animation.calculate(now, &hearing(MicSource::Bass, 0.5)), 0.0));
        assert!(close(animation.calculate(now, &hearing(MicSource::Bass, 1.0)), MAX));
        // another sound value doesn't move it
        assert!(close(animation.calculate(now, &hearing(MicSource::High, 1.0)), MIN));
    }

    #[test]
    fn switching_sound_value_keeps_the_sliders_sensitivity() {
        let now = time_at(1.0);
        let mut animation = animation(Variant::Sin, 0.0, now);
        animation.set_curve(Curve::Mic(MicSource::Bass), now, &quiet());
        // what the sensitivity slider under the curve records
        animation.values.insert("sensitivity".to_string(), 3.0);
        animation.set_curve(Curve::Mic(MicSource::High), now, &quiet());

        let value = animation.calculate(now, &hearing(MicSource::High, 0.2));
        assert!(close(value, MIN + 0.6 * (MAX - MIN)), "{value}");
    }

    #[test]
    fn only_a_preset_undoes_itself_a_mic_curve_the_user_picked_stays() {
        let now = time_at(1.0);
        let preset = Animation::mic_preset(now, MicSource::Bass, 10.0, 50.0);
        assert_eq!(preset.mic_preset_rest(), Some(10.0));

        let mut picked = animation(Variant::Sin, 0.0, now);
        picked.set_curve(Curve::Mic(MicSource::Bass), now, &quiet());
        assert_eq!(picked.mic_preset_rest(), None);
    }

    #[test]
    fn a_mic_curve_rests_at_the_bottom_while_the_microphone_is_off() {
        let now = time_at(1.0);
        let mut animation = animation(Variant::Sin, 200.0, now);
        animation.set_curve(Curve::Mic(MicSource::Level), now, &quiet());
        assert!(close(animation.calculate(now, &quiet()), MIN));
    }

    #[test]
    fn going_back_from_a_mic_curve_to_a_wave_carries_on_from_the_sound() {
        let now = time_at(2.0);
        let loud = hearing(MicSource::Level, 0.75);
        let mut animation = animation(Variant::Sin, 0.0, now);
        animation.set_curve(Curve::Mic(MicSource::Level), now, &loud);
        let following = animation.calculate(now, &loud);
        animation.set_curve(Curve::Wave(Variant::Triangle), now, &loud);
        assert!(close(animation.calculate(now, &loud), following));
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
