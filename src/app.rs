//! The window.

use crate::about;
use crate::batch;
use crate::brighten::brighten;
use crate::catalog::{self, Catalog, Saver};
use crate::chrome::{self, Command};
use crate::guide::Guide;
use crate::system::{self, Installed, Settings};
use crate::updates::install::{self, Outcome, Report};
use crate::updates::{self, Ready, Step, UpdateCheck};
use crate::view::{Filter, View};
use eframe::egui::{self, Color32, RichText};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

const PANEL: egui::Vec2 = egui::vec2(320.0, 320.0);

/// The keys, as the user guide lists them.
const KEYS: &[(&str, &str)] = &[
    ("F1", "User guide"),
    ("F5", "Refresh the list"),
    ("Esc", "Close the About or update window"),
];

enum Message {
    Catalog(Result<Catalog, String>),
    Picture(String, egui::ColorImage),
    Progress(String),
    /// An install, update or uninstall has ended.
    Done(Result<String, String>),
    /// A screen saver has been chosen, or has not.
    Chosen(Result<String, String>),
    /// What is installed and chosen now, as found by a look in the background.
    Scanned(HashMap<String, Installed>, Settings),
}

enum Action {
    Install(Saver),
    UpdateAll(Vec<Saver>),
    Uninstall(String, Installed),
    Use(String),
    Run(String, &'static str),
    Confirm(Option<String>),
}

pub struct App {
    /// The splash screen shown when the program starts.
    splash: crate::splash::Splash,
    ctx: egui::Context,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
    catalog: Catalog,
    view: View,
    filter: Filter,
    installed: HashMap<String, Installed>,
    settings: Settings,
    /// The installed saver that is the screen saver in use, worked out when something changes
    /// rather than at every frame.
    active: Option<String>,
    pictures: HashMap<String, egui::TextureHandle>,
    refreshing: bool,
    /// Whether an install, update or uninstall is under way.
    busy: bool,
    /// The saver whose Uninstall button was pressed once.
    confirming: Option<String>,
    status: Result<String, String>,
    had_focus: bool,
    about: about::AboutState,
    guide: Guide,
    /// Where updates of Osrung itself come from.
    updater: updates::Setup,
    /// The window of Check for updates, while it is open.
    update_check: Option<UpdateCheck>,
}

impl App {
    /// `report` is what the update's helper said, if it started this copy.
    pub fn new(ctx: egui::Context, report: Option<Report>) -> Self {
        ctx.set_fonts(crate::fonts::definitions());
        let (sender, receiver) = channel();
        // Someone whose update has just been installed is waiting to see how it went.
        let splash = if report.is_some() {
            crate::splash::Splash::skipped()
        } else {
            crate::splash::Splash::new()
        };
        let mut app = Self {
            splash,
            ctx,
            sender,
            receiver,
            catalog: catalog::load_cache(),
            view: View::load(),
            filter: Filter::default(),
            installed: system::installed(),
            settings: system::settings(),
            active: None,
            pictures: HashMap::new(),
            refreshing: false,
            busy: false,
            confirming: None,
            status: Ok(String::new()),
            had_focus: true,
            about: about::AboutState::default(),
            guide: Guide::default(),
            updater: updates::Setup::default(),
            update_check: None,
        };
        app.find_active();
        if app.catalog.is_stale() {
            app.refresh();
        } else {
            app.load_pictures();
        }
        if let Some(report) = report {
            app.status = said(&report);
        }
        app
    }

    /// Runs `work` off the window's thread, and repaints when it has sent its messages.
    fn spawn(&self, work: impl FnOnce(&dyn Fn(Message)) + Send + 'static) {
        let (sender, ctx) = (self.sender.clone(), self.ctx.clone());
        thread::spawn(move || {
            work(&|message| {
                // Sending fails only once the window has closed.
                let _ = sender.send(message);
                ctx.request_repaint();
            });
        });
    }

    fn refresh(&mut self) {
        self.refreshing = true;
        self.status = Ok(String::new());
        let previous = self.catalog.clone();
        self.spawn(move |send| {
            let fetched = catalog::fetch(&previous).map_err(|e| e.to_string());
            send(Message::Catalog(fetched));
        });
    }

    fn load_pictures(&self) {
        let savers = self.catalog.savers.clone();
        self.spawn(move |send| {
            for saver in savers {
                let Some(bytes) = catalog::screenshot(&saver) else {
                    continue;
                };
                let Ok(picture) = image::load_from_memory(&bytes) else {
                    // Not a picture, so not worth keeping to fail on again.
                    catalog::forget_screenshot(&saver);
                    continue;
                };
                let mut small = picture.thumbnail(640, 360).to_rgba8();
                brighten(&mut small);
                let size = [small.width() as usize, small.height() as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, small.as_raw());
                send(Message::Picture(saver.name, image));
            }
        });
    }

    fn rescan(&mut self) {
        self.installed = system::installed();
        self.settings = system::settings();
        self.find_active();
    }

    /// Looks at what is installed and chosen without holding up the window.
    fn rescan_in_background(&self) {
        self.spawn(|send| send(Message::Scanned(system::installed(), system::settings())));
    }

    fn find_active(&mut self) {
        self.active = self
            .catalog
            .savers
            .iter()
            .find(|s| {
                self.installed.contains_key(&s.name)
                    && self.settings.is_active(&system::saver_file(&s.name))
            })
            .map(|s| s.name.clone());
    }

    fn receive(&mut self) {
        while let Ok(message) = self.receiver.try_recv() {
            match message {
                Message::Catalog(result) => {
                    self.refreshing = false;
                    match result {
                        Ok(catalog) => {
                            self.catalog = catalog;
                            self.find_active();
                        }
                        Err(error) => self.status = Err(error),
                    }
                    self.load_pictures();
                }
                Message::Picture(name, image) => {
                    let texture = self.ctx.load_texture(&name, image, Default::default());
                    self.pictures.insert(name, texture);
                }
                Message::Progress(text) => self.status = Ok(text),
                Message::Chosen(result) => {
                    self.status = result;
                    self.settings = system::settings();
                    self.find_active();
                }
                Message::Scanned(installed, settings) => {
                    self.installed = installed;
                    self.settings = settings;
                    self.find_active();
                }
                Message::Done(result) => {
                    self.busy = false;
                    self.status = result;
                    self.rescan();
                }
            }
        }
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::Install(saver) => {
                self.busy = true;
                self.confirming = None;
                self.status = Ok(format!("Installing {}...", saver.name));
                self.spawn(move |send| {
                    let folder = catalog::data_dir().join("downloads");
                    let result = catalog::download(&saver, &folder)
                        .map_err(|e| e.to_string())
                        .and_then(|msi| {
                            let result = system::install(&msi).map_err(|e| e.to_string());
                            // A leftover installer is harmless.
                            let _ = std::fs::remove_file(msi);
                            result
                        });
                    send(Message::Done(result.map(|()| {
                        format!("Installed {} {}.", saver.name, saver.version)
                    })));
                });
            }
            Action::UpdateAll(savers) => {
                self.busy = true;
                self.confirming = None;
                self.spawn(move |send| {
                    let folder = catalog::data_dir().join("downloads");
                    let result =
                        batch::update_all(&savers, &folder, |text| send(Message::Progress(text)));
                    send(Message::Done(result));
                });
            }
            Action::Uninstall(name, installed) => {
                self.busy = true;
                self.confirming = None;
                self.status = Ok(format!("Uninstalling {name}..."));
                let was_active = self.settings.is_active(&system::saver_file(&name));
                self.spawn(move |send| {
                    let result = system::uninstall(&installed.product_code)
                        .map_err(|e| e.to_string())
                        .and_then(|()| {
                            if was_active {
                                system::set_active(None).map_err(|e| e.to_string())?;
                            }
                            Ok(format!("Uninstalled {name}."))
                        });
                    send(Message::Done(result));
                });
            }
            Action::Use(name) => {
                // Windows tells every program of the change and waits for them to answer, and one
                // that does not can keep it waiting for seconds.
                self.status = Ok(format!("Choosing {name}..."));
                self.spawn(move |send| {
                    let result = system::set_active(Some(&system::saver_file(&name)));
                    send(Message::Chosen(
                        result
                            .map(|()| format!("{name} is now your screen saver."))
                            .map_err(|e| e.to_string()),
                    ));
                });
            }
            Action::Run(name, switch) => {
                let result = system::run_saver(&system::saver_file(&name), switch);
                self.report(result, String::new());
            }
            Action::Confirm(name) => self.confirming = name,
        }
    }

    fn report(&mut self, result: std::io::Result<()>, success: String) {
        self.status = result.map(|()| success).map_err(|e| e.to_string());
        self.settings = system::settings();
        self.find_active();
    }

    fn chrome_state(&self) -> chrome::State {
        let updates = system::outdated(&self.catalog.savers, &self.installed).len();
        chrome::State {
            view: self.view,
            filter: self.filter,
            can_refresh: !self.refreshing,
            can_update: updates > 0 && !self.busy && !self.refreshing,
            updates,
        }
    }

    /// Does what was chosen from the menu or the toolbar.
    fn obey(&mut self, command: Command) {
        match command {
            Command::Refresh => self.refresh(),
            Command::UpdateAll => {
                let savers = system::outdated(&self.catalog.savers, &self.installed)
                    .into_iter()
                    .cloned()
                    .collect();
                self.act(Action::UpdateAll(savers));
            }
            Command::Show(view) => {
                self.view = view;
                view.save();
            }
            Command::Filter(filter) => self.filter = filter,
            Command::ScreenSaverSettings => {
                let result = system::open_control_panel();
                self.report(result, String::new());
            }
            Command::Guide => self.guide.bring_up(&self.ctx),
            Command::CheckForUpdates => {
                self.update_check = Some(UpdateCheck::start(&self.ctx, &self.updater.latest));
            }
            Command::About => self.about.open = true,
            Command::Exit => self.ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    /// Draws the window of Check for updates, and does what it asks for.
    fn update_window(&mut self, ctx: &egui::Context) {
        let Some(check) = &mut self.update_check else {
            return;
        };
        match check.show(ctx, &self.updater) {
            Step::Stay => {}
            Step::Close => self.update_check = None,
            Step::Install(ready) => {
                self.update_check = None;
                self.install_update(&ready);
            }
        }
    }

    /// Starts the helper that installs the download, and closes so that it can.
    fn install_update(&mut self, ready: &Ready) {
        let started = if self.busy {
            Err("Wait for the installation under way to finish, then update Osrung.".to_string())
        } else if (self.updater.others)() != Ok(false) {
            Err("Close the other copies of Osrung, then update again.".to_string())
        } else {
            install::prepare(ready)
                .and_then(|(helper, job)| (self.updater.launch)(&helper, &job))
                .map_err(|e| format!("Could not update Osrung: {e}"))
        };
        match started {
            Ok(()) => self.ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(why) => {
                updates::discard(ready);
                self.status = Err(why);
            }
        }
    }

    fn counts(&self, updates: usize) -> String {
        let savers = &self.catalog.savers;
        let installed = savers
            .iter()
            .filter(|s| self.installed.contains_key(&s.name))
            .count();
        let active = savers
            .iter()
            .find(|s| self.is_active(s))
            .map(|s| s.name.trim_end_matches("ScreenSaver"));
        chrome::summary(savers.len(), installed, updates, active)
    }

    /// Whether the saver has an installed copy that a newer version replaces.
    fn has_update(&self, saver: &Saver) -> bool {
        system::has_update(saver, &self.installed)
    }

    fn admitted(&self, filter: Filter, saver: &Saver) -> bool {
        filter.admits(
            self.installed.contains_key(&saver.name),
            self.has_update(saver),
        )
    }

    /// The savers the filter lets through.
    fn shown(&self) -> Vec<&Saver> {
        let all = &self.catalog.savers;
        all.iter()
            .filter(|s| self.admitted(self.filter, s))
            .collect()
    }

    /// The choice of which savers to show, with how many each would show.
    fn filter_bar(&self, ui: &mut egui::Ui) -> Option<Filter> {
        let mut chosen = None;
        ui.horizontal(|ui| {
            ui.label("Show:");
            for filter in Filter::ALL {
                let count = self
                    .catalog
                    .savers
                    .iter()
                    .filter(|s| self.admitted(filter, s))
                    .count();
                let text = format!("{} ({count})", filter.label());
                if ui.selectable_label(self.filter == filter, text).clicked() {
                    chosen = Some(filter);
                }
            }
        });
        ui.add_space(4.0);
        chosen
    }

    fn is_active(&self, saver: &Saver) -> bool {
        self.active.as_deref() == Some(saver.name.as_str())
    }

    fn picture(&self, ui: &mut egui::Ui, saver: &Saver, size: egui::Vec2) {
        let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        match self.pictures.get(&saver.name) {
            Some(texture) => egui::Image::new(texture)
                .maintain_aspect_ratio(true)
                .paint_at(ui, fit(texture.resolution_vec2(), area)),
            None => {
                ui.painter().rect_filled(area, 4.0, Color32::from_gray(40));
            }
        }
    }

    fn title(&self, ui: &mut egui::Ui, saver: &Saver) {
        ui.horizontal(|ui| {
            let title = saver.name.trim_end_matches("ScreenSaver");
            ui.label(RichText::new(title).strong().size(17.0));
            if self.is_active(saver) {
                ui.label(RichText::new("In use").color(Color32::from_rgb(80, 180, 90)));
            }
        });
    }

    fn version(&self, ui: &mut egui::Ui, saver: &Saver) {
        match self.installed.get(&saver.name) {
            Some(have) if self.has_update(saver) => {
                ui.label(format!(
                    "{} installed, {} available",
                    have.version, saver.version
                ));
            }
            Some(have) => {
                ui.label(format!("Installed {}", have.version));
            }
            None => {
                ui.label(format!("Version {}", saver.version));
            }
        }
    }

    fn description(&self, ui: &mut egui::Ui, saver: &Saver) {
        ui.add(egui::Label::new(&saver.description).truncate())
            .on_hover_text(&saver.description);
    }

    /// The one thing most likely wanted: install, else update, else use.
    fn main_button(&self, ui: &mut egui::Ui, saver: &Saver, actions: &mut Vec<Action>) {
        let idle = !self.busy;
        match self.installed.get(&saver.name) {
            None => {
                if ui.add_enabled(idle, egui::Button::new("Install")).clicked() {
                    actions.push(Action::Install(saver.clone()));
                }
            }
            Some(_) if self.has_update(saver) => {
                if ui.add_enabled(idle, egui::Button::new("Update")).clicked() {
                    actions.push(Action::Install(saver.clone()));
                }
            }
            Some(_) => {
                let active = self.is_active(saver);
                if !active && ui.button("Use").clicked() {
                    actions.push(Action::Use(saver.name.clone()));
                }
            }
        }
    }

    /// What can be done with an installed saver, apart from the main button.
    fn other_buttons(&self, ui: &mut egui::Ui, saver: &Saver, actions: &mut Vec<Action>) {
        if !self.installed.contains_key(&saver.name) {
            return;
        }
        // When the main button is Update, choosing the saver still needs one.
        if self.has_update(saver) && !self.is_active(saver) && ui.button("Use").clicked() {
            actions.push(Action::Use(saver.name.clone()));
        }
        if ui.button("Preview").clicked() {
            actions.push(Action::Run(saver.name.clone(), "/s"));
        }
        if ui.button("Configure").clicked() {
            actions.push(Action::Run(saver.name.clone(), "/c"));
        }
        if self.confirming.as_deref() != Some(&saver.name)
            && ui
                .add_enabled(!self.busy, egui::Button::new("Uninstall"))
                .clicked()
        {
            actions.push(Action::Confirm(Some(saver.name.clone())));
        }
    }

    /// The second press of Uninstall. Says whether it is being asked for.
    fn confirmation(&self, ui: &mut egui::Ui, saver: &Saver, actions: &mut Vec<Action>) -> bool {
        if self.confirming.as_deref() != Some(&saver.name) {
            return false;
        }
        let Some(have) = self.installed.get(&saver.name) else {
            return false;
        };
        if ui
            .add_enabled(!self.busy, egui::Button::new("Confirm uninstall"))
            .clicked()
        {
            actions.push(Action::Uninstall(saver.name.clone(), have.clone()));
        }
        if ui.button("Keep").clicked() {
            actions.push(Action::Confirm(None));
        }
        true
    }

    fn all_buttons(&self, ui: &mut egui::Ui, saver: &Saver, actions: &mut Vec<Action>) {
        ui.horizontal_wrapped(|ui| {
            self.main_button(ui, saver, actions);
            self.other_buttons(ui, saver, actions);
            self.confirmation(ui, saver, actions);
        });
    }

    fn panel(&self, ui: &mut egui::Ui, saver: &Saver, actions: &mut Vec<Action>) {
        self.picture(ui, saver, egui::vec2(PANEL.x, 180.0));
        self.title(ui, saver);
        self.description(ui, saver);
        ui.horizontal(|ui| {
            self.version(ui, saver);
            ui.hyperlink_to("GitHub", &saver.page);
        });
        self.all_buttons(ui, saver, actions);
    }

    fn row(&self, ui: &mut egui::Ui, saver: &Saver, actions: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            self.picture(ui, saver, egui::vec2(128.0, 72.0));
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    self.title(ui, saver);
                    self.version(ui, saver);
                    ui.hyperlink_to("GitHub", &saver.page);
                });
                self.description(ui, saver);
                self.all_buttons(ui, saver, actions);
            });
        });
        ui.separator();
    }

    /// Equal boxes, as many across as fit.
    fn panels(&self, ui: &mut egui::Ui, shown: &[&Saver], actions: &mut Vec<Action>) {
        ui.horizontal_wrapped(|ui| {
            for saver in shown {
                let layout = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(PANEL, layout, |ui| {
                    ui.set_min_size(PANEL);
                    ui.set_max_width(PANEL.x);
                    ui.push_id(&saver.name, |ui| self.panel(ui, saver, actions));
                });
            }
        });
    }

    fn savers(&self, ui: &mut egui::Ui, shown: &[&Saver], actions: &mut Vec<Action>) {
        match self.view {
            View::Panels => self.panels(ui, shown, actions),
            View::List => {
                for saver in shown {
                    ui.push_id(&saver.name, |ui| self.row(ui, saver, actions));
                }
            }
        }
    }
}

/// How an update of Osrung went, for the status bar.
fn said(report: &Report) -> Result<String, String> {
    let version = &report.version;
    match &report.outcome {
        Outcome::Installed => Ok(format!("Osrung was updated to {version}.")),
        Outcome::RestartNeeded => Ok(format!(
            "Osrung {version} is installed once Windows has restarted."
        )),
        Outcome::Cancelled => Err(format!(
            "Osrung {version} was not installed: the installation was cancelled."
        )),
        Outcome::Failed(why) => Err(format!(
            "Osrung {version} was not installed. {why} Log: {}",
            report.log.display()
        )),
    }
}

/// The largest rectangle of the picture's shape that fits in `area`, centered.
fn fit(size: egui::Vec2, area: egui::Rect) -> egui::Rect {
    let scale = (area.width() / size.x).min(area.height() / size.y);
    egui::Rect::from_center_size(area.center(), size * scale)
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive();
        // Windows' own dialogs may have changed things while the user was away.
        let focus = ctx.input(|i| i.focused);
        if focus && !self.had_focus {
            self.rescan_in_background();
        }
        self.had_focus = focus;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        // The program is not drawn until the splash screen is over.
        let ctx = ui.ctx().clone();
        if self.splash.show(&ctx) {
            return;
        }
        let state = self.chrome_state();
        let mut command = None;
        egui::Panel::top("menu").show(ui, |ui| {
            command = chrome::menu(ui, state);
        });
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_space(2.0);
            command = command.or(chrome::toolbar(ui, state));
            ui.add_space(2.0);
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            let working = self.refreshing || self.busy;
            chrome::status_bar(ui, &self.status, working, &self.counts(state.updates));
        });
        if ui.input(|i| i.key_pressed(egui::Key::F5)) && !self.refreshing {
            command = Some(Command::Refresh);
        }
        if ui.input(|i| i.key_pressed(egui::Key::F1)) {
            command = Some(Command::Guide);
        }
        let mut actions = Vec::new();
        egui::CentralPanel::default().show(ui, |ui| {
            let shown = self.shown();
            if self.catalog.savers.is_empty() {
                ui.label(if self.refreshing {
                    "Looking for screen savers..."
                } else {
                    "No screen savers found. Press F5 to try again."
                });
            } else {
                command = command.or(self.filter_bar(ui).map(Command::Filter));
                if shown.is_empty() {
                    ui.label(format!(
                        "No screen savers to show under \"{}\".",
                        self.filter.label()
                    ));
                }
            }
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| self.savers(ui, &shown, &mut actions));
        });
        self.guide.show(ui.ctx(), KEYS);
        about::show(ui.ctx(), &mut self.about);
        self.update_window(ui.ctx());
        if let Some(command) = command {
            self.obey(command);
        }
        for action in actions {
            self.act(action);
        }
    }
}
