use crate::{
    adjustable_dessin::AdjustableDessin, adjustable_variable::types::Context, mic::PresetStep,
    shapes::Shapes,
};
use egui::scroll_area::ScrollBarVisibility;
use nannou::prelude::*;

pub struct DessinWithVariables {
    pub variant: DessinVariant,
    pub variables: DessinVariables,
}

macro_rules! dessin_with_variables {
    ($($variant:ident => $variables:path),* $(,)?) => {
        // a single value lives in the model, so boxing the big variants would buy nothing
        #[allow(clippy::large_enum_variant)]
        #[derive(Reflect)]
        pub enum DessinVariables {
            $($variant($variables),)*
        }

        #[derive(PartialEq, Eq, Clone, Copy)]
        pub enum DessinVariant {
            $($variant,)*
        }

        impl DessinVariant {
            pub fn get_variables(&self) -> DessinVariables {
                match self {
                    $(Self::$variant => DessinVariables::$variant(<$variables>::default()),)*
                }
            }
        }

        impl DessinVariables {
            pub fn calculate_shapes(&mut self) -> Shapes {
                match self {
                    $(DessinVariables::$variant(variables) => variables.calculate_shapes(),)*
                }
            }

            pub fn update(&mut self, ui: &mut egui::Ui, osc_ctx: &Context, time: Time<Virtual>) -> (bool, Option<Color>) {
                match self {
                    $(DessinVariables::$variant(variables) => variables.update_dessin(ui, osc_ctx, time),)*
                }
            }
        }
    };
}

dessin_with_variables! {
    Polygon => crate::dessin_variant::Polygon,
    Star => crate::dessin_variant::Star,
    Composition1 => crate::dessin_variant::Composition1,
    Composition2 => crate::dessin_variant::Composition2,
    Jolygon => crate::dessin_variant::Jolygon,
    RawShape => crate::dessin_variant::RawShape,
    Dragon => crate::dessin_variant::Dragon,
    FractalStar => crate::dessin_variant::FractalStar,
    OrbitalCurve => crate::dessin_variant::curve::Orbital,
    RotatingCurve => crate::dessin_variant::curve::Rotating,
    SpiralCurve => crate::dessin_variant::curve::Spiral,
    LinearBipartite => crate::dessin_variant::linear::Bipartite,
    LinearModulo => crate::dessin_variant::linear::Modulo,
    LinearStick => crate::dessin_variant::linear::Stick,
    RegularSimpleFractal => crate::dessin_variant::simple_fractal::Regular,
    RoundedSimpleFractal => crate::dessin_variant::simple_fractal::Rounded,
    DeformedSimpleFractal => crate::dessin_variant::simple_fractal::Deformed,
    PolarCurve => crate::dessin_variant::polar_curve::PolarCurve,
}

impl DessinVariant {
    pub const ALL: &'static [(Self, &'static str)] = &[
        (Self::Polygon, "polygon"),
        (Self::Star, "star"),
        (Self::Composition1, "composition 1"),
        (Self::Composition2, "composition 2"),
        (Self::Jolygon, "jolygon"),
        (Self::RawShape, "raw shape"),
        (Self::Dragon, "dragon"),
        (Self::FractalStar, "fractal star"),
        (Self::OrbitalCurve, "orbital curve"),
        (Self::RotatingCurve, "rotating curve"),
        (Self::SpiralCurve, "spiral curve"),
        (Self::LinearBipartite, "linear bipartite"),
        (Self::LinearModulo, "linear modulo"),
        (Self::LinearStick, "linear stick"),
        (Self::RegularSimpleFractal, "regular simple fractal"),
        (Self::RoundedSimpleFractal, "rounded simple fractal"),
        (Self::DeformedSimpleFractal, "deformed simple fractal"),
        (Self::PolarCurve, "polar curve"),
    ];
}

impl DessinVariables {
    /// The drawing's ready-made mic preset: one or two controls, chosen per drawing so its
    /// shape changes with the sound. Start: they follow the microphone, each resting at its
    /// current value in silence so the drawing looks as designed until there is sound; controls
    /// the user already animates, and expressions that already use the microphone, are left
    /// alone. Stop: they go back to how they were, so the sliders drag again. Returns how many
    /// controls acted. Every drawing is listed, so a new one can't be added without choosing.
    pub fn mic_preset(&mut self, step: PresetStep) -> usize {
        use crate::mic::MicSource::{Bass, Level};
        let (level, bass) = (Level.key(), Bass.key());
        let s = step;

        let acted: Vec<bool> = match self {
            Self::Polygon(d) => vec![
                d.r.mic_preset(s, Level, 0.25),
                d.ad.mic_preset(s, Bass, 0.05),
            ],
            Self::Star(d) => vec![
                d.r.mic_preset(s, Level, 0.25),
                d.ad.mic_preset(s, Bass, 0.05),
            ],
            Self::Composition1(d) => vec![
                d.polygon_r.mic_preset(s, Level, 0.2),
                d.star_r.mic_preset(s, Bass, 0.2),
            ],
            Self::Composition2(d) => vec![
                d.rr.mic_preset(s, Level, 0.1),
                d.star_r.mic_preset(s, Bass, 0.2),
            ],
            Self::Jolygon(d) => vec![
                d.rr.mic_preset(s, Level, 0.2),
                d.an.mic_preset(s, Bass, 0.005),
            ],
            // its controls are only the shape and program to draw
            Self::RawShape(_) => vec![],
            Self::Dragon(d) => vec![d.l0.mic_preset(s, level, 0.5), d.a0.mic_preset(s, bass, 0.2)],
            Self::FractalStar(d) => vec![
                d.ll.mic_preset(s, Level, 0.2),
                d.aa.mic_preset(s, Bass, 0.005),
            ],
            Self::OrbitalCurve(d) => vec![
                d.r1.mic_preset(s, Level, 0.25),
                d.r2.mic_preset(s, bass, 0.5),
            ],
            Self::RotatingCurve(d) => vec![
                d.r1.mic_preset(s, Level, 0.2),
                d.r2.mic_preset(s, Bass, 0.2),
            ],
            Self::SpiralCurve(d) => vec![
                d.l.mic_preset(s, Level, 0.2),
                d.r.mic_preset(s, Bass, 0.2),
            ],
            Self::LinearBipartite(d) => vec![
                d.a.mic_preset_y(s, Level, 0.2),
                d.c.mic_preset_y(s, Bass, 0.2),
            ],
            Self::LinearModulo(d) => vec![
                d.y.mic_preset(s, level, 0.5),
                d.k1.mic_preset(s, Bass, 0.1),
            ],
            Self::LinearStick(d) => vec![d.r1.mic_preset(s, level, 0.5), d.r2.mic_preset(s, bass, 0.5)],
            Self::RegularSimpleFractal(d) => fractal_angle(d.angles.get_value_mut(), s),
            Self::RoundedSimpleFractal(d) => fractal_angle(d.angles.get_value_mut(), s),
            Self::DeformedSimpleFractal(d) => fractal_angle(d.angles.get_value_mut(), s),
            Self::PolarCurve(d) => vec![d.r.mic_preset(s, level, 0.5), d.a.mic_preset(s, bass, 0.3)],
        };
        acted.into_iter().filter(|acted| *acted).count()
    }
}

/// A simple fractal's second turn angle follows the bass: the whole fractal folds with it.
fn fractal_angle(angles: &mut [crate::adjustable_variable::types::F32], step: PresetStep) -> Vec<bool> {
    angles
        .get_mut(1)
        .map(|angle| angle.mic_preset(step, crate::mic::MicSource::Bass, 0.02))
        .into_iter()
        .collect()
}

impl DessinWithVariables {
    pub fn update(&mut self, ctx: &mut egui::Context) -> bool {
        let mut changed = false;

        egui::TopBottomPanel::top("active dessin").show(ctx, |ui| {
            egui::ScrollArea::horizontal()
                .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (variant, name) in DessinVariant::ALL {
                            changed |= ui
                                .selectable_value(&mut self.variant, *variant, *name)
                                .changed();
                        }
                    });
                });
        });

        if changed {
            self.variables = self.variant.get_variables();
        }

        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        adjustable_variable::types::Context,
        mic::{MicSource, LISTENING_KEY},
    };

    fn sound(value: f32) -> Context {
        let mut values: Vec<(String, f32)> = MicSource::ALL
            .iter()
            .map(|source| (source.key().to_string(), value))
            .collect();
        values.push((LISTENING_KEY.to_string(), 1.0));
        Context::new(&values)
    }

    // one frame of the side panel, as the app runs it, then the drawing it gives
    fn frame(variables: &mut DessinVariables, ctx: &Context) -> Shapes {
        let egui = egui::Context::default();
        let _ = egui.run(Default::default(), |egui| {
            egui::CentralPanel::default().show(egui, |ui| {
                variables.update(ui, ctx, Time::<Virtual>::default());
            });
        });
        variables.calculate_shapes()
    }

    fn start() -> PresetStep {
        PresetStep::Start(Time::default())
    }

    #[test]
    fn every_drawing_but_raw_shapes_gets_controls_that_follow_the_microphone() {
        for (variant, name) in DessinVariant::ALL {
            let followed = variant.get_variables().mic_preset(start());
            if *variant == DessinVariant::RawShape {
                assert_eq!(followed, 0);
            } else {
                assert!(followed >= 1, "{name} has nothing following the microphone");
            }
        }
    }

    #[test]
    fn in_silence_each_drawing_looks_as_designed_and_sound_changes_it() {
        for (variant, name) in DessinVariant::ALL {
            if *variant == DessinVariant::RawShape {
                continue;
            }
            let mut plain = variant.get_variables();
            let designed = frame(&mut plain, &sound(0.0));

            let mut quiet = variant.get_variables();
            quiet.mic_preset(start());
            assert!(frame(&mut quiet, &sound(0.0)) == designed, "{name} moved in silence");

            let mut loud = variant.get_variables();
            loud.mic_preset(start());
            assert!(frame(&mut loud, &sound(1.0)) != designed, "{name} didn't react to sound");
        }
    }

    #[test]
    fn starting_again_does_not_stack_the_presets() {
        for (variant, name) in DessinVariant::ALL {
            let mut variables = variant.get_variables();
            variables.mic_preset(start());
            assert_eq!(variables.mic_preset(start()), 0, "{name}");
        }
    }

    #[test]
    fn stopping_hands_every_control_back_as_it_was() {
        for (variant, name) in DessinVariant::ALL {
            if *variant == DessinVariant::RawShape {
                continue;
            }
            let mut plain = variant.get_variables();
            let designed = frame(&mut plain, &sound(0.0));

            let mut variables = variant.get_variables();
            let started = variables.mic_preset(start());
            frame(&mut variables, &sound(0.7)); // listened a while
            assert_eq!(variables.mic_preset(PresetStep::Stop), started, "{name} kept some");

            // the drawing is as designed and sound no longer moves it
            assert!(frame(&mut variables, &sound(0.0)) == designed, "{name} didn't go back");
            assert!(frame(&mut variables, &sound(1.0)) == designed, "{name} still follows");
            // and every control is free again (nothing left animating)
            assert_eq!(variables.mic_preset(start()), started, "{name} left one ticked");
        }
    }

    #[test]
    fn a_preset_whose_expression_was_edited_is_left_as_edited() {
        let mut variables = DessinVariant::LinearStick.get_variables();
        variables.mic_preset(start());
        let DessinVariables::LinearStick(stick) = &mut variables else {
            unreachable!()
        };
        stick.r1.update_expr("150.0 * mic_level");
        variables.mic_preset(PresetStep::Stop);
        let DessinVariables::LinearStick(stick) = &variables else {
            unreachable!()
        };
        assert_eq!(stick.r1.expr(), "150.0 * mic_level");
        assert_eq!(stick.r2.expr(), "100.0", "the untouched one goes back");
    }
}
