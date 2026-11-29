use super::{Polygon, Star};
use crate::{
    adjustable_dessin::AdjustableDessin,
    adjustable_variable::types::{F32Variant, F32, U32},
    shapes::{Segment, Shape, Shapes},
};
use adjustable_dessin_derive::DefaultAdjustableDessin;
use nannou::prelude::*;

#[derive(Clone, Debug, PartialEq, Reflect, DefaultAdjustableDessin)]
#[reflect(Default)]
pub struct Composition2 {
    pub polygon_k: U32,
    pub polygon_r: F32,
    pub polygon_ad: F32,
    pub star_k: U32,
    pub star_h: U32,
    pub star_r: F32,
    pub star_ad: F32,
    pub n: U32,  // # stars
    pub rr: F32, // reduction coefficient from one star to the next & the distance between the center of the spiral and the center of successive stars
}

impl Composition2 {
    pub fn calculate_shapes(&mut self) -> Shapes {
        let mut shapes = Shapes::new();
        let mut shape = Shape::new();

        let mut polygon = Polygon {
            k: self.polygon_k.clone(),
            r: self.polygon_r.clone(),
            ad: self.polygon_ad.clone(),
        };

        let mut star = Star {
            k: self.star_k.clone(),
            h: self.star_h.clone(),
            r: self.star_r.clone(),
            ad: self.star_ad.clone(),
        };

        let rr = self.rr.get_value();

        for i in 0..self.n.get_value() {
            // star i is rr^i the size of the first, measured from the original radii (scaling the
            // previous star's radius would shrink them by rr^(1+2+…+i))
            let scale = rr.powi(i as i32);
            polygon.r.set_value(self.polygon_r.get_value() * scale);
            star.r.set_value(self.star_r.get_value() * scale);

            let polygon_point = polygon.calculate_point(i);

            let mut segment = Segment::new();

            for j in 0..star.k.get_value() {
                let star_point = star.calculate_point(j);
                let point = star_point + polygon_point;
                segment.push(point);
            }

            segment.push(segment[0]);
            shape.push(segment);
        }

        shapes.push(shape);

        shapes
    }
}

impl Default for Composition2 {
    fn default() -> Self {
        Self {
            polygon_k: U32::new(5, 3..=20),
            polygon_r: F32::new(0.27, F32Variant::Length),
            polygon_ad: F32::new(0.5, F32Variant::Angle),
            star_k: U32::new(25, 5..=100),
            // 12 was the default, but outside 3..=5 the slider clamped it to 5 on the first
            // frame, so 5 is what this drawing has always shown
            star_h: U32::new(5, 3..=5),
            star_r: F32::new(0.22, F32Variant::Length),
            star_ad: F32::new(0.5, F32Variant::Angle),
            n: U32::new(32, 1..=100),
            rr: F32::new(0.9, F32Variant::None(0.7..=1.3)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_star_is_rr_times_the_size_of_the_one_before() {
        let mut composition = Composition2::default();
        let first = composition.star_r.get_value();
        let rr = composition.rr.get_value();
        let shapes = composition.calculate_shapes();

        for (i, star) in shapes[0].iter().enumerate() {
            let points = &star[..star.len() - 1]; // the last point closes the star
            let center = points.iter().fold(Vec2::ZERO, |sum, p| sum + *p) / points.len() as f32;
            let radius = points[0].distance(center);
            let expected = first * rr.powi(i as i32);
            assert!(
                (radius - expected).abs() < 1e-3 * first,
                "star {i} has radius {radius}, not {expected}"
            );
        }
    }
}
