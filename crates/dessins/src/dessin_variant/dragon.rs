use crate::{
    adjustable_dessin::AdjustableDessin,
    adjustable_variable::types::{Context, ExpressionF32, Pt2, VecU32, U32},
    shapes::{Segment, Shape, Shapes, NP},
};
use adjustable_dessin_derive::DefaultAdjustableDessin;
use nannou::prelude::*;

#[derive(Clone, Debug, Reflect, DefaultAdjustableDessin)]
#[reflect(Default)]
pub struct Dragon {
    pub n: U32,            // depth of recursion
    pub l0: ExpressionF32, // initial length
    pub a0: ExpressionF32, // initial length
    pub p0: Pt2,           // initial position
    pub rules: VecU32,     // turning rules
}

impl Dragon {
    pub fn calculate_shapes(&mut self) -> Shapes {
        let mut shapes = Shapes::new();
        let mut shape = Shape::new();
        let mut segment = Segment::new();

        let n = self.n.get_value() as usize;

        if n != self.rules.get_value().len() - 1 {
            self.rules = VecU32::new(vec![0; n + 1], 0..=1);
            self.l0.insert_ctx_entry("n", self.n.get_value() as f32);
            self.a0.insert_ctx_entry("n", self.n.get_value() as f32);
            self.l0.eval_expr();
            self.a0.eval_expr();
        }

        let p0 = self.p0.get_value();
        let l0 = self.l0.get_value();
        let a0 = self.a0.get_value();

        segment.push(p0);

        let mut p0 = p0;
        let mut p1 = p0;
        let mut p2 = p0;

        let mut current_angle = a0;

        let nn = 2_i32.pow(n as u32) - 1;

        fn step_segment(p0: &mut Point2, p1: &mut Point2, p2: &mut Point2, step: Point2) {
            *p0 = *p1;
            *p1 = *p2;
            *p2 += step;
        }

        for i in 0..=nn {
            if i == 0 {
                step_segment(
                    &mut p0,
                    &mut p1,
                    &mut p2,
                    pt2(l0 * current_angle.cos(), l0 * current_angle.sin()),
                );
            } else {
                let mut ii = i;
                let mut j = 0;

                while ii % 2 == 0 {
                    ii /= 2;
                    j += 1;
                }

                let aa = (self.rules.get_value()[n - j].get_value() as i32 * 2 - 1) as f32
                    * ((((ii - 1) / 2) % 2) * 2 - 1) as f32
                    * PI
                    / 2.0;
                current_angle += aa;

                step_segment(
                    &mut p0,
                    &mut p1,
                    &mut p2,
                    pt2(l0 * current_angle.cos(), l0 * current_angle.sin()),
                );
            }

            segment.push((p0 + pt2(3.0, 3.0) * p1) / pt2(4.0, 4.0));
            segment.push((p2 + pt2(3.0, 3.0) * p1) / pt2(4.0, 4.0));
        }

        shape.push(segment);
        shapes.push(shape);

        shapes
    }

    fn default_l0_expr() -> String {
        "480 / (math::sqrt(2.0) ^ n)".to_string()
    }

    fn default_a0_expr() -> String {
        "-pi / 4 * (n - 2)".to_string()
    }
}

impl Default for Dragon {
    fn default() -> Self {
        let n = 6;
        let rules = vec![0; n as usize + 1];
        let l0_fn = |n: u32| NP as f32 / (2.0_f32.sqrt().powf(n as f32));
        let a0_fn = |n: u32| (n - 2) as f32 * -PI / 4.0;
        let p0_fn = || pt2(-(NP as f32) / 6.0, -(NP as f32) / 2.5);

        let ctx = Context::new(&[("n".to_string(), n as f32)]);
        let l0 = ExpressionF32::new(
            Self::default_l0_expr(),
            Self::default_l0_expr(),
            ctx,
            Default::default(),
            l0_fn(n),
            0.0..=300.0,
            1.0,
        );

        let ctx = Context::new(&[("n".to_string(), n as f32), ("pi".to_string(), PI)]);
        let a0 = ExpressionF32::new(
            Self::default_a0_expr(),
            Self::default_a0_expr(),
            ctx,
            Default::default(),
            a0_fn(n),
            -180.0..=180.0,
            1.0,
        );

        Self {
            n: U32::new(n, 2..=14),
            l0,
            a0,
            p0: Pt2::new(p0_fn()),
            rules: VecU32::new(rules, 0..=1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_expression_falls_back_to_its_own_default() {
        let dragon = Dragon::default();
        assert_eq!(dragon.l0.default_expr(), Dragon::default_l0_expr());
        assert_eq!(dragon.a0.default_expr(), Dragon::default_a0_expr());
    }
}
