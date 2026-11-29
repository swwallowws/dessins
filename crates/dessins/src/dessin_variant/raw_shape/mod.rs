use crate::{
    adjustable_dessin::AdjustableDessin, adjustable_variable::types::Context, shapes::Shapes,
};
use nannou::prelude::*;
use raw_shape_program::*;
use raw_shape_variant::*;

mod raw_shape_program;
mod raw_shape_variant;

#[derive(Clone, Debug, PartialEq, Reflect)]
#[reflect(Default)]
pub struct RawShape {
    #[reflect(ignore)]
    pub shape_variant: RawShapeVariant,
    #[reflect(ignore)]
    pub program_variant: RawShapeProgram,
}

impl RawShape {
    pub fn calculate_shapes(&mut self) -> Shapes {
        let mut raw_shape_decoder = RawShapeDecoder::new(&self.shape_variant);
        self.program_variant
            .calculate_shapes(&mut raw_shape_decoder)
    }
}

impl AdjustableDessin for RawShape {
    fn update_variables(
        &mut self,
        ui: &mut egui::Ui,
        _osc_ctx: &Context,
        _time: Time<Virtual>,
    ) -> bool {
        let mut changed = false;
        changed |= self.shape_variant.update(ui);
        ui.separator();
        changed |= self.program_variant.update(ui);
        ui.separator();
        changed
    }
}

impl Default for RawShape {
    fn default() -> Self {
        Self {
            shape_variant: RawShapeVariant::Horse,
            program_variant: RawShapeProgram::Program1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPES: [RawShapeVariant; 4] = [
        RawShapeVariant::Horse,
        RawShapeVariant::Lion,
        RawShapeVariant::BirdFish,
        RawShapeVariant::Smurf,
    ];

    const PROGRAMS: [RawShapeProgram; 13] = [
        RawShapeProgram::Program1,
        RawShapeProgram::Program2,
        RawShapeProgram::Program3,
        RawShapeProgram::Program4,
        RawShapeProgram::Program5,
        RawShapeProgram::Program6,
        RawShapeProgram::Program7,
        RawShapeProgram::Program8,
        RawShapeProgram::Program9,
        RawShapeProgram::Program10,
        RawShapeProgram::Program11,
        RawShapeProgram::Program12,
        RawShapeProgram::Program13,
    ];

    // The number of points in each stroke as the data spells them: 1000.0 starts a stroke,
    // 2000.0 ends the drawing.
    fn strokes_in_data(variant: &RawShapeVariant) -> Vec<usize> {
        let data = RawShapeDecoder::new(variant).data;
        let mut strokes = vec![];
        let mut i = 0;
        loop {
            if data[i] == 2000.0 {
                return strokes;
            }
            if data[i] == 1000.0 {
                strokes.push(0);
                i += 1;
            }
            *strokes.last_mut().unwrap() += 1;
            i += 2;
        }
    }

    #[test]
    fn every_copy_draws_every_stroke_including_the_last() {
        for shape_variant in SHAPES {
            let expected = strokes_in_data(&shape_variant);
            for program_variant in PROGRAMS {
                let label = format!("{shape_variant:?} {program_variant:?}");
                let mut raw_shape = RawShape {
                    shape_variant: shape_variant.clone(),
                    program_variant,
                };
                let shapes = raw_shape.calculate_shapes();
                assert!(!shapes.is_empty(), "{label} drew nothing");
                for copy in shapes.iter() {
                    let drawn: Vec<usize> = copy.iter().map(|segment| segment.len()).collect();
                    assert_eq!(drawn, expected, "{label}");
                }
            }
        }
    }
}
