//! The Video Editing section while its workspace is starting, or when it couldn't open. Going to the section opens the workspace itself (`crate::video`).
use crate::state::State;
use crate::theme::{self as t, *};
use crate::views;
use crate::widgets as w;
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, s: &mut State) {
    views::page_header(ui, s, "Video Editing", Some("Edit videos by chatting with an agent, in a workspace of its own."), |_, _| {});
    egui::Frame::new().inner_margin(egui::Margin { left: views::EDGE, right: views::EDGE, top: 20, bottom: 20 }).show(ui, |ui| {
        ui.set_max_width(560.0);
        ui.spacing_mut().item_spacing.y = 14.0;
        if let Some(e) = s.video.error.clone() { w::wrap(ui, e, t::ui(13.0), EMBER); }
        if s.video.opening() { w::text(ui, "Opening…", t::ui(13.0), TEXT2); }
        else if w::primary(ui, "Open Video Editing", true).clicked() { s.open_video(); }
    });
}
