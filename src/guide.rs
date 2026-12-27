//! Help > User guide: a window with the contents at the left and the guide
//! beside it. It is built into the program, ends with the list of keys, and is
//! to be kept in step with the program.

use std::collections::HashMap;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self};
use eframe::egui::{
    Align, FontId, Layout, RichText, ScrollArea, TextureHandle, Ui, Vec2, Visuals, vec2,
};

/// The size of the guide's text (points).
const SIZE: f32 = 14.5;
/// What a paragraph starts with if it is an item of a list...
const ITEM: &str = "• ";
/// ...or a subheading within a section.
const SUBHEADING: &str = "## ";
/// The window's title, which also identifies it.
const TITLE: &str = "Osrung user guide";
/// The width of the list of contents (points).
const CONTENTS: f32 = 220.0;
/// The title of the last section, the keys.
const KEYS: &str = "Keys";

/// A picture under a section.
struct Picture {
    name: &'static str,
    png: &'static [u8],
}

macro_rules! picture {
    ($name:literal) => {
        Picture {
            name: $name,
            png: include_bytes!(concat!("../docs/images/", $name, ".png")),
        }
    };
}

struct Section {
    title: &'static str,
    /// Paragraphs; one may start with [`ITEM`] or [`SUBHEADING`].
    text: &'static [&'static str],
    pictures: &'static [Picture],
}

const GUIDE: &[Section] = &[
    Section {
        title: "Getting started",
        text: &[
            "Osrung installs, updates, chooses and removes the CodeGator screen savers. Press F1 at any time to open this guide.",
            "When it starts, Osrung lists the screen savers published on GitHub, each with a picture, a short description, its version and a link to its page. It marks what is already installed on this computer.",
            "## Your first screen saver",
            "• Install: Press Install on the one you want, and approve Windows' request for administrator rights.",
            "• Use: When it is installed, press Use to make it your screen saver.",
            "• Try it: Press Preview to see it straight away. Move the mouse or press a key to come back.",
        ],
        pictures: &[],
    },
    Section {
        title: "The window",
        text: &[
            "• Top: The menu (File, View, Tools and Help) and the toolbar.",
            "• Middle: The screen savers.",
            "• Bottom: The status bar. The latest message is on the left. On the right are how many screen savers there are, how many are installed, how many have updates, and which one is in use.",
            "The toolbar has Refresh, Update all, Panels, List and Screen saver settings. Point at a button to see what it does. Update all can be pressed only when there is something to update.",
        ],
        pictures: &[picture!("window")],
    },
    Section {
        title: "Panels, list and filters",
        text: &[
            "Choose Panels or List, on the toolbar or in the View menu. Panels shows large pictures, as many across as fit the window. List shows one screen saver to a row. Osrung remembers your choice.",
            "Above the screen savers, Show narrows them to All, Installed, Not installed, or only those with an Update waiting. Each choice says how many it would show. The same choices are in the View menu. Osrung starts by showing all of them.",
            "Some screen savers are very dark, so Osrung brightens their pictures here to make them easier to see. The screen savers themselves are not changed.",
        ],
        pictures: &[],
    },
    Section {
        title: "Installing and updating",
        text: &[
            "• Install: Downloads the newest version and installs it for everyone who uses this computer. Windows asks for administrator rights.",
            "• Update: Shown in place of Install when a newer version than yours has been published.",
            "• Update all: Downloads every newer version, then asks for administrator rights once and installs them one after another. If some cannot be installed, the status bar names them.",
            "Each download is checked against the checksum published with it, and is not run if they differ. One installation can run at a time, so the buttons wait while one is under way.",
            "If you say No to Windows' request, nothing is changed.",
        ],
        pictures: &[],
    },
    Section {
        title: "Choosing your screen saver",
        text: &[
            "• Use: Makes it your screen saver and turns screen saving on. It is then marked In use.",
            "• Preview: Shows it full screen at once. Move the mouse or press a key to stop it.",
            "• Configure: Opens the screen saver's own settings.",
            "How long Windows waits before starting it, and whether you must sign in afterwards, are set in Windows' Screen Saver Settings. Open it with Screen saver settings on the toolbar or in the Tools menu. Osrung notices changes you make there when you come back to it.",
        ],
        pictures: &[],
    },
    Section {
        title: "Uninstalling",
        text: &[
            "Press Uninstall, then Confirm uninstall, or Keep to change your mind. Windows asks for administrator rights.",
            "If you uninstall the screen saver that is in use, Osrung also clears that choice, so choose another with Use if you still want one.",
        ],
        pictures: &[],
    },
    Section {
        title: "Staying up to date",
        text: &[
            "Osrung keeps the list it got from GitHub for six hours. Press F5, or Refresh on the toolbar, to ask again now.",
            "GitHub allows only so many requests an hour from one address. If Osrung says the limit is used up, try again later; the list it already has stays on screen.",
            "## Updating Osrung itself",
            "Choose Help > Check for updates to see whether a newer Osrung has been released. Osrung asks GitHub only when you do this, and downloads nothing until you say so.",
            "• Update now: For an installed copy. Downloads the new version, checks that it is signed by CodeGator's key, closes Osrung, installs it and starts Osrung again. Windows asks for administrator rights.",
            "• Open the download page: For a portable copy, or if you would rather install it yourself.",
            "Your screen savers are not touched. Update them with Update all.",
        ],
        pictures: &[],
    },
    Section {
        title: "If something goes wrong",
        text: &[
            "• Nothing is listed: Check your internet connection, then press F5.",
            "• Windows calls the publisher unknown: Osrung and the screen savers are not code-signed.",
            "• Another installation is running: Wait for it to finish, then try again.",
            "• Windows Installer failed with a code: Try again. If it fails again, restart Windows first.",
            "• A screen saver is missing: Only those with a released Windows installer are listed.",
            "Osrung keeps its list, pictures and view choice in the CodeGator\\Osrung folder of your local application data (%LOCALAPPDATA%\\CodeGator\\Osrung). It is safe to delete while Osrung is closed.",
            "Uninstalling Osrung leaves your screen savers installed. Uninstall them first if you want them gone.",
        ],
        pictures: &[],
    },
];

/// The guide's window and where the reader is in it.
#[derive(Default)]
pub struct Guide {
    pub open: bool,
    /// A section chosen in the contents, until it has been scrolled to.
    wanted: Option<usize>,
    /// The section being read.
    reading: usize,
    pictures: HashMap<&'static str, TextureHandle>,
}

/// Every section's title, the keys last.
fn titles() -> impl Iterator<Item = &'static str> {
    GUIDE.iter().map(|s| s.title).chain([KEYS])
}

impl Guide {
    /// Open the window, in front of any other.
    pub fn bring_up(&mut self, ctx: &egui::Context) {
        self.open = true;
        let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::unique(TITLE));
        ctx.move_to_top(layer);
    }

    /// Draw the window, if it is open. `keys` are the shortcuts and what they
    /// do.
    pub fn show(&mut self, ctx: &egui::Context, keys: &[(&str, &str)]) {
        if !self.open {
            return;
        }
        let screen = ctx.content_rect();
        // Large, for reading, with room around it where there is any.
        let size = vec2(
            (screen.width() - 80.0).clamp(360.0, 920.0),
            (screen.height() - 120.0).max(260.0),
        );
        let mut open = true;
        egui::Window::new(TITLE)
            .id(egui::Id::unique(TITLE))
            .open(&mut open)
            .collapsible(false)
            .default_size(size)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(screen.center())
            .show(ctx, |ui| {
                let row = ui.available_size().max(vec2(360.0, 200.0));
                ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Min), |ui| {
                    ui.set_height(row.y);
                    ui.vertical(|ui| {
                        ui.set_width(CONTENTS);
                        self.contents(ui, row.y);
                    });
                    ui.separator();
                    ui.vertical(|ui| self.text(ui, row.y, keys));
                });
            });
        self.open = open;
    }

    fn contents(&mut self, ui: &mut Ui, height: f32) {
        ui.label(RichText::new("Contents").strong().size(16.0));
        ui.add_space(4.0);
        ScrollArea::vertical()
            .id_salt("guide-contents")
            .max_height(height - 28.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, title) in titles().enumerate() {
                    let text = RichText::new(title).size(14.5);
                    if ui.selectable_label(self.reading == i, text).clicked() {
                        self.wanted = Some(i);
                    }
                }
            });
    }

    fn text(&mut self, ui: &mut Ui, height: f32, keys: &[(&str, &str)]) {
        ScrollArea::vertical()
            .id_salt("guide-text")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // A margin before the window's edge and the scroll bar.
                ui.set_max_width(ui.available_width() - 14.0);
                // The section being read is the last whose title has reached
                // the top.
                let top = ui.clip_rect().top() + 40.0;
                let mut reading = 0;
                for (i, title) in titles().enumerate() {
                    let heading = ui.label(RichText::new(title).strong().size(19.0));
                    if heading.rect.top() <= top {
                        reading = i;
                    }
                    if self.wanted == Some(i) {
                        heading.scroll_to_me(Some(Align::TOP));
                        self.wanted = None;
                    }
                    ui.add_space(4.0);
                    match GUIDE.get(i) {
                        Some(section) => self.section(ui, section),
                        None => key_list(ui, keys),
                    }
                    ui.add_space(18.0);
                }
                // So that the last sections can be brought to the top too.
                ui.add_space(height * 0.7);
                self.reading = reading;
            });
    }

    fn section(&mut self, ui: &mut Ui, section: &Section) {
        for text in section.text {
            paragraph(ui, text);
            ui.add_space(5.0);
        }
        for picture in section.pictures {
            self.picture(ui, picture);
            ui.add_space(6.0);
        }
    }

    /// A picture no wider than the text, read when first shown.
    fn picture(&mut self, ui: &mut Ui, picture: &Picture) {
        let texture = self.pictures.entry(picture.name).or_insert_with(|| {
            // Smoothed, as it is shown smaller than it is.
            let smooth =
                egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
            ui.ctx()
                .load_texture(picture.name, decode(picture.png), smooth)
        });
        let full: Vec2 = texture.resolution_vec2();
        let width = full.x.min(ui.available_width());
        let size = full * (width / full.x.max(1.0));
        ui.add(egui::Image::new((texture.id(), size)));
    }
}

/// A subheading, an item of a list or a plain paragraph.
fn paragraph(ui: &mut Ui, text: &str) {
    if let Some(title) = text.strip_prefix(SUBHEADING) {
        ui.add_space(6.0);
        ui.label(RichText::new(title).strong().size(16.0));
    } else if let Some(item) = text.strip_prefix(ITEM) {
        // Beside its bullet, so that further lines are indented too.
        ui.horizontal_top(|ui| {
            ui.add_space(4.0);
            ui.label(RichText::new("•").size(SIZE));
            let item = item_text(ui.visuals(), item);
            ui.add(egui::Label::new(item).wrap());
        });
    } else {
        ui.label(RichText::new(text).size(SIZE));
    }
}

/// An item of a list, what comes before its first ": " standing out.
fn item_text(visuals: &Visuals, item: &str) -> LayoutJob {
    let end = item.find(": ").map_or(0, |colon| colon + 1);
    let (term, rest) = item.split_at(end);
    let mut job = LayoutJob::default();
    for (part, color) in [
        (term, visuals.strong_text_color()),
        (rest, visuals.text_color()),
    ] {
        let format = TextFormat::simple(FontId::proportional(SIZE), color);
        job.append(part, 0.0, format);
    }
    job
}

fn decode(png: &[u8]) -> egui::ColorImage {
    let image = image::load_from_memory(png)
        .map(|i| i.to_rgba8())
        .unwrap_or_default();
    let size = [image.width() as usize, image.height() as usize];
    egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw())
}

fn key_list(ui: &mut Ui, keys: &[(&str, &str)]) {
    egui::Grid::new("guide-keys")
        .num_columns(2)
        .striped(true)
        .show(ui, |ui| {
            for (key, what) in keys {
                ui.label(RichText::new(*key).monospace().size(13.5));
                ui.label(RichText::new(*what).size(SIZE));
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_section_has_text_and_a_title_of_its_own() {
        let mut all: Vec<&str> = titles().collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
        for section in GUIDE {
            assert!(!section.text.is_empty(), "{}", section.title);
        }
    }

    #[test]
    fn no_paragraph_has_stray_spaces() {
        for text in GUIDE.iter().flat_map(|s| s.text) {
            assert!(!text.contains("  ") && text.trim() == *text, "{text:?}");
        }
    }

    #[test]
    fn the_term_of_a_list_item_stands_out() {
        let visuals = Visuals::light();
        let job = item_text(&visuals, "Wire: Click a pin.");
        assert_eq!(job.text, "Wire: Click a pin.");
        assert_eq!(job.sections.len(), 2);
        assert_eq!(job.sections[0].format.color, visuals.strong_text_color());
        assert_eq!(job.sections[1].format.color, visuals.text_color());
    }

    #[test]
    fn the_pictures_can_be_read() {
        for picture in GUIDE.iter().flat_map(|s| s.pictures) {
            let image = decode(picture.png);
            assert!(
                image.width() > 400 && image.height() > 200,
                "{}",
                picture.name
            );
        }
    }
}
