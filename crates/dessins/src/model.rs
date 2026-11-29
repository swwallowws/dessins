use crate::{
    adjustable_variable::types::Context,
    dessin_with_variables::{DessinVariant, DessinWithVariables},
    export::add_export_svg_button,
    mic::{Mic, PresetStep, LISTENING_KEY},
    osc::Osc,
    shapes::{Shapes, WEIGHT},
};
use bevy_egui::EguiContexts;
use nannou::prelude::*;

#[derive(Resource)]
pub struct Model {
    active_dessin: DessinWithVariables,
    osc: Osc,
    mic: Mic,
    // the drawing whose controls were last set to follow the microphone, while it listens
    mic_presets_for: Option<DessinVariant>,
    points: Shapes,
    // TODO: animate
    pub color: Color,
    export_status: Option<String>,
}

impl Model {
    pub fn new(variant: DessinVariant) -> Self {
        Self {
            active_dessin: DessinWithVariables {
                variant,
                variables: variant.get_variables(),
            },
            osc: Osc::default(),
            mic: Mic::default(),
            mic_presets_for: None,
            points: Shapes::new_non_empty(),
            color: Color::srgb(random(), random(), random()),
            export_status: None,
        }
    }

    pub fn initialized(&self) -> bool {
        self.points != Shapes::new_non_empty()
    }

    pub fn calculate_shapes(&mut self) {
        self.points = self.active_dessin.variables.calculate_shapes();
    }

    pub fn draw_points(&self, draw: Single<&Draw>) {
        self.points.iter().for_each(|shape| {
            shape.iter().for_each(|segment| {
                let points_colored = segment.iter().copied().map(|point| (point, self.color));
                draw.polyline()
                    .weight(WEIGHT)
                    .points_colored(points_colored);
            })
        });
    }

    pub fn update_active_dessin(
        &mut self,
        mut egui_ctx: EguiContexts,
        time: Time<Virtual>,
    ) -> (bool, Option<Color>) {
        let ctx = egui_ctx.ctx_mut();

        let mut changed = false;
        changed |= self.active_dessin.update(ctx);

        let mut color_changed = None;
        let mut osc_ctx = Context::new(Default::default());

        egui::SidePanel::left("osc and variables").show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                add_export_svg_button(ui, &self.points, &mut self.export_status);
                ui.separator();
                osc_ctx = self.osc.update(ui);
                ui.separator();
                // the sound values join the OSC ones: sliders and expressions read both
                osc_ctx.extend(self.mic.update(ui).iter().map(|(k, v)| (k.clone(), *v)));
                ui.separator();

                // when listening starts, or the drawing changes while it listens, the drawing's
                // ready-made controls follow the sound; when it stops they go back to how they
                // were, so their sliders drag again
                let listening = osc_ctx.get(LISTENING_KEY).is_some_and(|on| *on > 0.5);
                let variant = self.active_dessin.variant;
                if !listening {
                    if self.mic_presets_for.take() == Some(variant) {
                        self.active_dessin.variables.mic_preset(PresetStep::Stop);
                        changed = true;
                    }
                } else if self.mic_presets_for != Some(variant) {
                    self.active_dessin
                        .variables
                        .mic_preset(PresetStep::Start(time));
                    self.mic_presets_for = Some(variant);
                    changed = true;
                }

                let res = self.active_dessin.variables.update(ui, &osc_ctx, time);
                changed |= res.0;
                color_changed = res.1;
            });
        });

        (changed, color_changed)
    }
}
