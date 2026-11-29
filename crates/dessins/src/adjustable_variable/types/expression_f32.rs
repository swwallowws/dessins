use crate::{
    adjustable_variable::{AdjustableVariable, UpdateVariableParams},
    mic::PresetStep,
};
use bevy::reflect::Reflect;
use evalexpr::{ContextWithMutableVariables, HashMapContext};
use nannou::prelude::*;
use std::{collections::HashMap, ops::RangeInclusive};

#[derive(Clone, Debug, PartialEq, Reflect)]
pub struct Context(HashMap<String, f32>);

#[derive(Clone, Debug, PartialEq, Reflect)]
pub struct ExpressionF32 {
    expr: String,
    default_expr: String,
    // the last expression that evaluated, used while `expr` doesn't
    last_valid_expr: String,
    // a ready-made mic preset's text and the text it replaced, to undo it when listening stops
    before_mic_preset: Option<String>,
    mic_preset_expr: Option<String>,
    ctx: Context,
    ctx_ext: HashMap<String, ()>,
    value: f32,
    range: RangeInclusive<f32>,
    step: f32,
}

impl ExpressionF32 {
    pub fn new(
        expr: String,
        default_expr: String,
        ctx: Context,
        ctx_ext: HashMap<String, ()>,
        value: f32,
        range: RangeInclusive<f32>,
        step: f32,
    ) -> Self {
        Self {
            last_valid_expr: expr.clone(),
            before_mic_preset: None,
            mic_preset_expr: None,
            expr,
            default_expr,
            ctx,
            ctx_ext,
            value,
            range,
            step,
        }
    }

    /// Evaluates the expression as typed. When it doesn't evaluate (a typo, or a value that
    /// hasn't arrived over OSC yet), the last expression that did is used and the typed text
    /// is kept, so nothing the user wrote is lost.
    pub fn eval_expr(&mut self) -> f32 {
        let ctx = Self::evaluatable_ctx(&self.ctx);
        let value = match evalexpr::eval_number_with_context(&self.expr, &ctx) {
            Ok(value) => {
                if self.last_valid_expr != self.expr {
                    self.last_valid_expr = self.expr.clone();
                }
                value
            }
            Err(_) => evalexpr::eval_number_with_context(&self.last_valid_expr, &ctx)
                .or_else(|_| evalexpr::eval_number_with_context(&self.default_expr, &ctx))
                .expect("default expression has to evaluate"),
        };

        self.value = value as f32;
        self.value
    }

    pub fn default_expr(&self) -> &str {
        &self.default_expr
    }

    pub fn expr(&self) -> &str {
        &self.expr
    }

    /// A drawing's ready-made mic preset. Start: the expression swells with a sound value,
    /// `(expr) * (1 + amount * mic_…)`, so silence leaves it as it was; one that already uses
    /// the microphone is left as the user wrote it. Stop: the text from before, unless the user
    /// has edited it since. Returns whether it acted.
    pub fn mic_preset(&mut self, step: PresetStep, key: &str, amount: f32) -> bool {
        match step {
            PresetStep::Start(_) => {
                if self.expr.contains("mic_") {
                    return false;
                }
                let applied = format!("({}) * (1 + {amount} * {key})", self.expr);
                self.before_mic_preset = Some(std::mem::replace(&mut self.expr, applied.clone()));
                self.mic_preset_expr = Some(applied);
                true
            }
            PresetStep::Stop => {
                let (Some(before), Some(applied)) =
                    (self.before_mic_preset.take(), self.mic_preset_expr.take())
                else {
                    return false;
                };
                if self.expr != applied {
                    return false;
                }
                self.expr = before.clone();
                self.last_valid_expr = before;
                true
            }
        }
    }

    /// The typed text doesn't evaluate. A valid edit that hasn't been applied yet (the user
    /// clicked away instead of pressing Enter) is not invalid.
    fn is_invalid(&self) -> bool {
        self.expr != self.last_valid_expr
            && evalexpr::eval_number_with_context(&self.expr, &Self::evaluatable_ctx(&self.ctx))
                .is_err()
    }

    pub fn update_expr(&mut self, expr: &str) {
        self.expr = expr.to_string();
    }

    pub fn get_ctx_keys(&self) -> Vec<String> {
        self.ctx.keys().cloned().collect()
    }

    pub fn insert_ctx_entry(&mut self, key: &str, value: f32) {
        self.ctx.insert(key, value);
    }

    pub fn get_value(&self) -> f32 {
        self.value
    }

    pub fn evaluatable_ctx(context: &Context) -> HashMapContext {
        let mut ctx = HashMapContext::new();
        context.iter().for_each(|(k, v)| {
            ctx.set_value(k.to_string(), evalexpr::Value::Float(*v as f64))
                .expect("context must be valid");
        });

        ctx
    }
}

impl ExpressionF32 {
    fn add_textedit_with_label(
        &mut self,
        ui: &mut egui::Ui,
        osc_ctx: &Context,
        label: &str,
    ) -> bool {
        let mut changed = false;
        ui.label(label);

        // red once the user has left an expression that doesn't evaluate, never while typing
        let id = ui.make_persistent_id(label);
        let typing = ui.memory(|memory| memory.has_focus(id));
        let show_invalid = self.is_invalid() && !typing;

        let mut text_edit = egui::TextEdit::singleline(&mut self.expr)
            .id(id)
            .desired_width(120.0);
        if show_invalid {
            text_edit = text_edit.text_color(ui.visuals().error_fg_color);
        }
        let response = text_edit.show(ui);

        let lost_focus = response.response.lost_focus();
        let has_focus = response.response.has_focus();

        let new_expr_input = lost_focus && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let possible_new_osc_ctx = !lost_focus && !has_focus;

        if new_expr_input || possible_new_osc_ctx {
            let mut new_osc_ctx = false;

            osc_ctx.iter().for_each(|(k, v)| {
                if self.ctx.get(k).is_none() {
                    new_osc_ctx = true;
                    self.ctx.insert(k, *v);
                }

                if let Some(self_v) = self.ctx.get(k) {
                    if self_v != v {
                        new_osc_ctx = true;
                        self.ctx.insert(k, *v);
                    }
                }
            });

            if new_expr_input || new_osc_ctx {
                let ctx = Self::evaluatable_ctx(&self.ctx);
                if let Ok(value) = evalexpr::eval_number_with_context(&self.expr, &ctx) {
                    self.value = value as f32;
                    self.last_valid_expr = self.expr.clone();
                    changed = true;
                }
            }
        }

        response.response.on_hover_ui(|ui| {
            if show_invalid {
                ui.colored_label(ui.visuals().error_fg_color, "doesn't evaluate, drawing with");
                ui.label(&self.last_valid_expr);
                ui.separator();
            }
            ui.label("default");
            ui.style_mut().interaction.selectable_labels = true;
            ui.label(&self.default_expr);
            ui.style_mut().interaction.selectable_labels = false;
            ui.separator();
            ui.label("context");
            egui::Grid::new("context").num_columns(2).show(ui, |ui| {
                self.ctx.0.iter().for_each(|(k, v)| {
                    if !self.ctx_ext.contains_key(k) {
                        ui.label(k);
                        ui.label(format!("{}", v));
                        ui.end_row();
                    }
                });
            });
        });

        changed
    }
}

impl AdjustableVariable for ExpressionF32 {
    fn update(&mut self, params: UpdateVariableParams) -> bool {
        let UpdateVariableParams {
            ui,
            osc_ctx,
            time: _time,
            name,
        } = params;

        self.add_textedit_with_label(ui, osc_ctx, &name)
    }
}

impl Context {
    pub fn new(inner: &[(String, f32)]) -> Self {
        Self(inner.iter().cloned().collect())
    }

    fn insert(&mut self, key: &str, value: f32) {
        self.0.insert(key.to_string(), value);
    }
}

impl core::ops::Deref for Context {
    type Target = HashMap<String, f32>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl core::ops::DerefMut for Context {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expression(expr: &str, default_expr: &str) -> ExpressionF32 {
        ExpressionF32::new(
            expr.to_string(),
            default_expr.to_string(),
            Context::new(&[("i".to_string(), 3.0)]),
            Default::default(),
            0.0,
            0.0..=100.0,
            1.0,
        )
    }

    #[test]
    fn an_expression_that_does_not_evaluate_keeps_the_last_one_that_did() {
        let mut expr = expression("i * 3", "i * 2");
        assert_eq!(expr.eval_expr(), 9.0);

        expr.update_expr("i * 4");
        assert_eq!(expr.eval_expr(), 12.0);

        expr.update_expr("i *");
        assert_eq!(expr.eval_expr(), 12.0, "falls back to the last expression that worked");
        assert_eq!(expr.expr, "i *", "the typed text is kept");
    }

    #[test]
    fn only_text_that_does_not_evaluate_counts_as_invalid() {
        let mut expr = expression("i * 3", "i * 2");
        expr.update_expr("i * 5"); // edited, then clicked away without Enter
        assert!(!expr.is_invalid(), "a valid edit that isn't applied yet is not invalid");
        expr.update_expr("i *");
        assert!(expr.is_invalid());
    }

    #[test]
    fn a_value_not_yet_in_the_context_does_not_lose_the_expression() {
        let mut expr = expression("i * 3", "i * 2");
        expr.update_expr("i * osc_gain");
        assert_eq!(expr.eval_expr(), 9.0);

        expr.insert_ctx_entry("osc_gain", 10.0);
        assert_eq!(expr.eval_expr(), 30.0, "works once the value arrives");
    }
}
