//! The borderless filter field at the top of the panel.

use egui::{Frame, Margin, TextEdit, Ui};

use super::View;
use crate::state::State;
use crate::theme::{font, metrics, type_size, Face};

const PLACEHOLDER: &str = "Filter or type a port…";

/// Draws the search field and pushes edits into `state`.
pub(super) fn show(ui: &mut Ui, state: &mut State, view: &View<'_>, focus: bool) {
    let mut text = state.filter().to_owned();
    let edit = TextEdit::singleline(&mut text)
        .hint_text(egui::RichText::new(PLACEHOLDER).color(view.c(|p| p.faint)))
        .font(font(Face::Ui, type_size::PRIMARY))
        .text_color(view.c(|p| p.text))
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .desired_width(f32::INFINITY);
    let pad = metrics::PAD_X as i8;
    let response = Frame::NONE
        .inner_margin(Margin::symmetric(pad, 0))
        .show(ui, |ui| {
            ui.set_min_height(metrics::SEARCH_HEIGHT);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(edit)
            })
            .inner
        })
        .inner;
    if focus || !response.has_focus() {
        response.request_focus();
    }
    if response.changed() {
        state.set_filter(text);
    }
}
