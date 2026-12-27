//! Osrung: get, choose and remove CodeGator's screen savers.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
mod app;
mod batch;
mod brighten;
mod catalog;
mod chrome;
mod fonts;
mod guide;
mod http;
mod splash;
mod system;
mod updates;
mod view;

fn main() -> eframe::Result {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == batch::SWITCH) {
        std::process::exit(batch::run(&args[1..]));
    }
    // The copy of Osrung that installs an update has no window of its own.
    if let [flag, job] = args.as_slice()
        && flag == updates::install::INSTALL
    {
        updates::install::run_helper(job.as_ref());
        return Ok(());
    }
    // Started again after an update, with how it went.
    let report = match args.as_slice() {
        [flag, report] if flag == updates::install::AFTER => {
            updates::install::take_report(report.as_ref())
        }
        _ => None,
    };
    std::thread::spawn(updates::install::tidy);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            // Hidden until the splash screen, which has a window of its own, is over. (A
            // restart after an update has no splash.)
            .with_visible(report.is_some())
            .with_icon(icon())
            .with_inner_size([1040.0, 720.0])
            .with_min_inner_size([420.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Osrung",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc.egui_ctx.clone(), report)))),
    )
}

/// The icon for the program's window.
fn icon() -> eframe::egui::IconData {
    let png: &[u8] = include_bytes!("../assets/icon.png");
    let image = image::load_from_memory(png)
        .expect("the icon is a PNG")
        .into_rgba8();
    eframe::egui::IconData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    }
}
