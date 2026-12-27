//! What surrounds the screen savers: the menu, the toolbar and the status bar.

use crate::view::{Filter, View};
use eframe::egui::{self, Align, Color32, FontId, Layout, TextFormat, text::LayoutJob};
use egui_phosphor::regular as icon;

/// Something chosen from the menu or the toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Refresh,
    UpdateAll,
    Show(View),
    Filter(Filter),
    ScreenSaverSettings,
    Guide,
    CheckForUpdates,
    About,
    Exit,
}

/// What the menu and toolbar need to know to draw themselves.
#[derive(Clone, Copy)]
pub struct State {
    pub view: View,
    pub filter: Filter,
    pub can_refresh: bool,
    pub can_update: bool,
    /// How many installed savers have a newer version.
    pub updates: usize,
}

impl State {
    fn update_label(&self) -> String {
        match self.updates {
            0 => "Update all".to_string(),
            n => format!("Update all ({n})"),
        }
    }
}

fn view_icon(view: View) -> &'static str {
    match view {
        View::Panels => icon::SQUARES_FOUR,
        View::List => icon::LIST,
    }
}

pub fn menu(ui: &mut egui::Ui, state: State) -> Option<Command> {
    let mut chosen = None;
    let mut item = |ui: &mut egui::Ui, enabled: bool, button: egui::Button, command| {
        if ui.add_enabled(enabled, button).clicked() {
            chosen = Some(command);
        }
    };
    egui::MenuBar::new().ui(ui, |ui| {
        ui.menu_button("File", |ui| {
            let refresh = egui::Button::new("Refresh").shortcut_text("F5");
            item(ui, state.can_refresh, refresh, Command::Refresh);
            let update = egui::Button::new(state.update_label());
            item(ui, state.can_update, update, Command::UpdateAll);
            ui.separator();
            item(ui, true, egui::Button::new("Exit"), Command::Exit);
        });
        ui.menu_button("View", |ui| {
            for view in View::ALL {
                let button = egui::Button::selectable(state.view == view, view.label());
                item(ui, true, button, Command::Show(view));
            }
            ui.separator();
            for filter in Filter::ALL {
                let button = egui::Button::selectable(state.filter == filter, filter.label());
                item(ui, true, button, Command::Filter(filter));
            }
        });
        ui.menu_button("Tools", |ui| {
            let button = egui::Button::new("Screen saver settings");
            item(ui, true, button, Command::ScreenSaverSettings);
        });
        ui.menu_button("Help", |ui| {
            let button = egui::Button::new("User guide").shortcut_text("F1");
            item(ui, true, button, Command::Guide);
            let button = egui::Button::new("Check for updates");
            item(ui, true, button, Command::CheckForUpdates);
            ui.separator();
            item(ui, true, egui::Button::new("About Osrung"), Command::About);
        });
    });
    chosen
}

/// A toolbar button: a picture with its name under it.
fn tool(icon: &str, label: &str) -> egui::Button<'static> {
    let mut job = LayoutJob {
        halign: Align::Center,
        ..Default::default()
    };
    // The placeholder color becomes whatever the button's state calls for.
    let format = |size| TextFormat::simple(FontId::proportional(size), Color32::PLACEHOLDER);
    job.append(icon, 0.0, format(22.0));
    job.append(&format!("\n{label}"), 0.0, format(12.0));
    egui::Button::new(job)
        .frame_when_inactive(false)
        .min_size(egui::vec2(64.0, 48.0))
}

pub fn toolbar(ui: &mut egui::Ui, state: State) -> Option<Command> {
    let mut chosen = None;
    let mut item = |ui: &mut egui::Ui, enabled: bool, button: egui::Button, command, tip: &str| {
        if ui.add_enabled(enabled, button).on_hover_text(tip).clicked() {
            chosen = Some(command);
        }
    };
    ui.horizontal_wrapped(|ui| {
        item(
            ui,
            state.can_refresh,
            tool(icon::ARROWS_CLOCKWISE, "Refresh"),
            Command::Refresh,
            "Look for screen savers and new versions (F5)",
        );
        item(
            ui,
            state.can_update,
            tool(icon::DOWNLOAD_SIMPLE, &state.update_label()),
            Command::UpdateAll,
            "Install every newer version",
        );
        ui.separator();
        for view in View::ALL {
            let button = tool(view_icon(view), view.label()).selected(state.view == view);
            let tip = format!("Show as {}", view.label().to_lowercase());
            item(ui, true, button, Command::Show(view), &tip);
        }
        ui.separator();
        item(
            ui,
            true,
            tool(icon::MONITOR, "Screen saver settings"),
            Command::ScreenSaverSettings,
            "Open Windows' Screen Saver Settings",
        );
    });
    chosen
}

/// The counts at the right of the status bar.
pub fn summary(total: usize, installed: usize, updates: usize, active: Option<&str>) -> String {
    let mut parts = vec![
        format!("{total} screen savers"),
        format!("{installed} installed"),
    ];
    match updates {
        0 => {}
        1 => parts.push("1 update".to_string()),
        n => parts.push(format!("{n} updates")),
    }
    if let Some(name) = active {
        parts.push(format!("In use: {name}"));
    }
    parts.join("  \u{00B7}  ")
}

/// The latest message on the left, the counts on the right.
pub fn status_bar(
    ui: &mut egui::Ui,
    message: &Result<String, String>,
    working: bool,
    counts: &str,
) {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(egui::RichText::new(counts).weak());
            ui.separator();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if working {
                    ui.spinner();
                }
                let text = match message {
                    Ok(text) if text.is_empty() && working => egui::RichText::new("Working..."),
                    Ok(text) if text.is_empty() => egui::RichText::new("Ready"),
                    Ok(text) => egui::RichText::new(text),
                    Err(error) => egui::RichText::new(error).color(ui.visuals().error_fg_color),
                };
                let full = text.text().to_string();
                ui.add(egui::Label::new(text).truncate())
                    .on_hover_text(full);
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_leaves_out_what_there_is_none_of() {
        assert_eq!(
            summary(12, 0, 0, None),
            "12 screen savers  \u{00B7}  0 installed"
        );
        assert_eq!(
            summary(12, 10, 1, Some("KoiPond")),
            "12 screen savers  \u{00B7}  10 installed  \u{00B7}  1 update  \u{00B7}  In use: KoiPond"
        );
    }
}
