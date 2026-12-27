//! The fonts of the interface, as in Dunbrec.

use std::sync::Arc;

use eframe::egui::{FontData, FontDefinitions, FontFamily};

/// The ordinary font of Windows, Segoe UI, if it is there. It is first, so it draws what it
/// has; egui's own fonts follow, with its fixed-width one also standing in for ordinary text:
/// it has the arrows that the others lack, which otherwise show as empty boxes.
pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let windows = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    let segoe = std::fs::read(std::path::Path::new(&windows).join("Fonts\\segoeui.ttf"));
    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        family.push("Hack".to_owned());
        if let Ok(bytes) = segoe {
            fonts
                .font_data
                .insert("Segoe UI".to_owned(), Arc::new(FontData::from_owned(bytes)));
            family.insert(0, "Segoe UI".to_owned());
        }
    }
    // The toolbar's pictures: Phosphor's, as in Dunbrec.
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    fonts
}
