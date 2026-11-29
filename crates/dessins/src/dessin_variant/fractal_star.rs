use crate::{
    adjustable_dessin::{update_from_reflect, AdjustableDessin},
    adjustable_variable::types::{Context, F32Variant, Pt2, F32, U32},
    shapes::{Segment, Shape, Shapes},
};
use nannou::prelude::*;

const MAX_POINTS: u64 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Reflect)]
#[reflect(Default)]
pub struct FractalStar {
    pub n: U32,
    pub k: U32,
    pub ra: F32,
    pub ll: F32,
    pub aa: F32,
    pub p0: Pt2,
    pub a0: F32,
    // the last drawing stopped at MAX_POINTS before the star was complete
    #[reflect(ignore)]
    pub cut_short: bool,
}

impl AdjustableDessin for FractalStar {
    fn update_variables(
        &mut self,
        ui: &mut egui::Ui,
        osc_ctx: &Context,
        time: Time<Virtual>,
    ) -> bool {
        let changed = update_from_reflect(self, ui, osc_ctx, time);
        if self.cut_short {
            ui.label(format!(
                "drawing stops at {MAX_POINTS} points: lower n or k to see the whole star"
            ));
        }
        changed
    }
}

impl FractalStar {
    pub fn calculate_shapes(&mut self) -> Shapes {
        let mut shapes = Shapes::new();
        let mut shape = Shape::new();
        let mut segment = Segment::new();

        let mut p0 = self.p0.get_value();
        let mut a0 = self.a0.get_value();

        let n = self.n.get_value() as u64;
        let k = self.k.get_value() as u64;

        // n·(n-1)^(k-1) points: past a million the drawing stops there (and says so) instead of
        // overflowing or freezing the app at the top of the sliders' ranges
        let full = (n - 1)
            .checked_pow(k as u32 - 1)
            .and_then(|power| power.checked_mul(n));
        let count = full.map_or(MAX_POINTS, |count| count.min(MAX_POINTS));
        self.cut_short = full.is_none_or(|count| count > MAX_POINTS);

        for i in 0..count {
            let mut i1 = i;
            let mut h = 0;

            while i1 % (n - 1) == 0 && h < (k - 1) {
                i1 /= n - 1;
                h += 1;
            }

            let l0 = self.ll.get_value() * self.ra.get_value().powf((k - 1 - h) as f32);
            a0 += self.aa.get_value();

            let point = p0 + pt2(l0 * a0.cos(), l0 * a0.sin());

            segment.push(point);
            p0 = point;
        }

        shape.push(segment);
        shapes.push(shape);

        shapes
    }
}

impl Default for FractalStar {
    fn default() -> Self {
        let aa = F32::new(4.0 / 5.0, F32Variant::Angle);
        let ll = F32::new(1.0, F32Variant::Length);

        let mut a0 = aa.clone();
        a0.set_value(-a0.get_value());
        let p0 = Pt2::new(pt2((-ll.get_value()) / 2.0, 0.0));

        Self {
            n: U32::new(5, 3..=20),
            k: U32::new(5, 2..=12),
            ra: F32::new(0.35, F32Variant::None(0.2..=1.8)),
            ll,
            aa,
            a0,
            p0,
            cut_short: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(n: u32, k: u32) -> (usize, bool) {
        let mut star = FractalStar::default();
        star.n.set_value(n);
        star.k.set_value(k);
        let points = star.calculate_shapes()[0][0].len();
        (points, star.cut_short)
    }

    #[test]
    fn draws_every_point_while_there_are_few() {
        assert_eq!(draw(5, 5), (5 * 4usize.pow(4), false));
    }

    #[test]
    fn the_top_of_the_ranges_neither_overflows_nor_freezes() {
        assert_eq!(draw(20, 12), (MAX_POINTS as usize, true));
    }

    #[test]
    fn a_star_cut_short_says_so() {
        // 5·4^11 is about 21 million points: it fits a u32 but is stopped at the cap
        assert_eq!(draw(5, 12), (MAX_POINTS as usize, true));
    }
}
