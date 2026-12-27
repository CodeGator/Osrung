//! The splash screen: a sentry dozes off on the bridge, his snores drift up and become the
//! program's name, and a sheep wakes him.
//!
//! Drawn entirely with egui's painter, in a window of its own. Call [`Splash::show`] once per
//! frame; while it returns `true` the program should draw nothing.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, pos2, vec2};

const NAME: &str = "OSRUNG";
const TAGLINE: &str = "SCREEN SAVERS";
const QUIP: &str = "\u{201c}Just resting my eyes.\u{201d}";

const WINDOW: [f32; 2] = [640.0, 380.0];

/// Seconds: eyes begin to droop, the helmet slips, the first snore, the sheep sets off, the bleat.
const T_DROWSY: f32 = 0.9;
const T_SLIP: f32 = 2.1;
const T_SNORE: f32 = 2.4;
const T_SHEEP: f32 = 4.7;
const T_BAA: f32 = 6.2;
const FADE: f32 = 0.45;
const TOTAL: f32 = 8.8;

/// The splash screen's state.
#[derive(Debug, Default)]
pub(crate) struct Splash {
    start: Option<f64>,
    done: bool,
}

impl Splash {
    /// A splash that starts at the first call to [Splash::show].
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// A splash that is already over: none is shown.
    pub(crate) fn skipped() -> Self {
        Self {
            start: None,
            done: true,
        }
    }

    /// Shows the splash in a window of its own while the program's window is hidden, and shows
    /// the program when it is over. Returns `true` while it is still showing.
    pub(crate) fn show(&mut self, ctx: &egui::Context) -> bool {
        if self.done {
            return false;
        }
        let now = ctx.input(|i| i.time);
        let start = *self.start.get_or_insert(now);
        let t = (now - start) as f32;
        ctx.send_viewport_cmd_to(
            egui::ViewportId::ROOT,
            egui::ViewportCommand::Visible(false),
        );
        let size = vec2(WINDOW[0], WINDOW[1]);
        let mut builder = egui::ViewportBuilder::default()
            .with_title("Osrung")
            .with_inner_size(size)
            .with_decorations(false)
            .with_resizable(false)
            .with_taskbar(false)
            .with_always_on_top();
        if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
            builder = builder.with_position(((monitor - size) * 0.5).to_pos2());
        }
        let mut skip = false;
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("osrung_splash"),
            builder,
            |ui, _class| {
                skip = ui.input(|i| {
                    i.pointer.any_click()
                        || i.events
                            .iter()
                            .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
                });
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        let rect = ui.max_rect();
                        let mut painter = ui.painter_at(rect);
                        painter.set_opacity(1.0 - smooth((t - (TOTAL - FADE)) / FADE));
                        draw(&painter, rect.min, t);
                    });
            },
        );
        if skip || t >= TOTAL {
            self.done = true;
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
            ctx.request_repaint();
            return false;
        }
        ctx.request_repaint();
        true
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn lerp(a: f32, b: f32, f: f32) -> f32 {
    a + (b - a) * f
}

fn hash(i: u32) -> f32 {
    let x = ((i as f32) * 127.1 + 311.7).sin() * 43758.547;
    x - x.floor()
}

fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

fn draw(p: &egui::Painter, o: Pos2, t: f32) {
    let at = |x: f32, y: f32| o + vec2(x, y);
    let poly = |pts: &[(f32, f32)], fill: Color32| {
        p.add(Shape::convex_polygon(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            fill,
            Stroke::NONE,
        ));
    };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32, fill: Color32| {
        p.rect_filled(Rect::from_min_max(at(x0, y0), at(x1, y1)), r, fill);
    };
    let limb = |a: Pos2, b: Pos2, w: f32, col: Color32| {
        p.line_segment([a, b], Stroke::new(w, col));
        p.circle_filled(a, w * 0.5, col);
        p.circle_filled(b, w * 0.5, col);
    };

    // Night sky, stars and moon.
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(at(0.0, 0.0), rgb(10, 16, 40));
    mesh.colored_vertex(at(640.0, 0.0), rgb(10, 16, 40));
    mesh.colored_vertex(at(640.0, 280.0), rgb(48, 70, 112));
    mesh.colored_vertex(at(0.0, 280.0), rgb(48, 70, 112));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));
    for i in 0..70u32 {
        let a = 0.3 + 0.5 * (0.5 + 0.5 * (t * 2.0 + i as f32).sin());
        p.circle_filled(
            at(hash(i) * 640.0, hash(i + 100) * 190.0),
            0.6 + hash(i + 200),
            rgba(235, 240, 255, a),
        );
    }
    p.circle_filled(at(68.0, 62.0), 40.0, rgba(250, 244, 214, 0.08));
    p.circle_filled(at(68.0, 62.0), 27.0, rgb(246, 240, 210));
    p.circle_filled(at(59.0, 55.0), 5.0, rgb(226, 220, 192));
    p.circle_filled(at(77.0, 72.0), 3.5, rgb(226, 220, 192));

    // The hill, with the Heroes standing on it.
    p.add(Shape::ellipse_filled(
        at(450.0, 300.0),
        vec2(260.0, 72.0),
        rgb(24, 40, 56),
    ));
    for (x, h, w) in [
        (336.0, 17.0, 8.0),
        (372.0, 25.0, 10.0),
        (412.0, 31.0, 11.0),
        (458.0, 27.0, 12.0),
        (500.0, 34.0, 11.0),
        (540.0, 22.0, 9.0),
        (574.0, 16.0, 8.0),
    ] {
        let base = 300.0 - 72.0 * (1.0 - ((x - 450.0_f32) / 260.0).powi(2)).sqrt() + 3.0;
        rect(
            x - w * 0.5,
            base - h,
            x + w * 0.5,
            base,
            3.0,
            rgb(98, 116, 144),
        );
    }

    // River, then the bridge's far parapet and its deck.
    rect(0.0, 262.0, 640.0, 300.0, 0.0, rgb(28, 48, 82));
    for i in 0..40u32 {
        let x = (hash(i + 7) * 640.0 + t * 9.0) % 640.0;
        let y = 266.0 + hash(i + 31) * 24.0;
        p.line_segment(
            [at(x, y), at(x + 12.0, y)],
            Stroke::new(1.0, rgba(160, 190, 230, 0.35)),
        );
    }
    rect(0.0, 280.0, 640.0, 316.0, 0.0, rgb(92, 94, 104));
    rect(0.0, 275.0, 640.0, 284.0, 2.0, rgb(128, 130, 138));
    for row in 0..2u32 {
        let y = 284.0 + 16.0 * row as f32;
        for i in 0..15u32 {
            let x = i as f32 * 46.0 + row as f32 * 23.0;
            p.line_segment(
                [at(x, y), at(x, y + 16.0)],
                Stroke::new(1.0, rgb(66, 68, 78)),
            );
        }
        p.line_segment(
            [at(0.0, y + 16.0), at(640.0, y + 16.0)],
            Stroke::new(1.0, rgb(66, 68, 78)),
        );
    }
    rect(0.0, 316.0, 640.0, 380.0, 0.0, rgb(70, 66, 66));
    for i in 0..60u32 {
        let x = hash(i + 400) * 640.0;
        let y = 322.0 + hash(i + 500) * 54.0;
        p.add(Shape::ellipse_filled(
            at(x, y),
            vec2(9.0, 3.5),
            rgb(86, 82, 80),
        ));
    }

    // ---- the sentry
    let drowsy = smooth((t - T_DROWSY) / 1.3);
    let slip = smooth((t - T_SLIP) / 0.25);
    let wake = smooth((t - T_BAA - 0.05) / 0.12);
    let asleep = drowsy * (1.0 - wake);
    let slid = slip * (1.0 - smooth((t - T_BAA - 0.3) / 0.2));
    // His head dips and catches itself on the way down, then settles and breathes.
    let nod = if t < T_SLIP {
        (((t - T_DROWSY).max(0.0) * 5.0).sin().max(0.0)) * 9.0 * drowsy
    } else {
        8.0 + (t * 2.6).sin() * 2.0
    } * (1.0 - wake);
    let jump = if t > T_BAA {
        ((t - T_BAA) / 0.35).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let hop = (jump * std::f32::consts::PI).sin() * 20.0;
    let cx = 150.0 + 9.0 * asleep;
    let lift = -hop;

    let skin = rgb(226, 170, 132);
    let skin_dark = rgb(184, 128, 98);
    let mail = rgb(120, 128, 142);
    let tabard = rgb(150, 44, 48);
    let leather = rgb(96, 62, 40);
    let steel = rgb(176, 186, 200);

    p.add(Shape::ellipse_filled(
        at(158.0, 352.0),
        vec2(72.0, 8.0),
        rgba(0, 0, 0, 0.35),
    ));
    // Legs and boots.
    for side in [-1.0_f32, 1.0] {
        limb(
            at(cx + side * 16.0, 284.0 + lift),
            at(150.0 + side * 24.0, 340.0 + lift),
            22.0,
            rgb(70, 60, 58),
        );
        limb(
            at(150.0 + side * 24.0, 326.0 + lift),
            at(150.0 + side * 25.0, 346.0 + lift),
            24.0,
            leather,
        );
        limb(
            at(150.0 + side * 25.0, 347.0 + lift),
            at(150.0 + side * 38.0, 347.0 + lift),
            13.0,
            leather,
        );
    }
    let sy = 208.0 + 5.0 * asleep + lift;
    // Mail shirt, tabard and belt.
    poly(
        &[
            (cx - 30.0, sy - 8.0),
            (cx + 30.0, sy - 8.0),
            (cx + 44.0, sy + 8.0),
            (cx + 36.0, 296.0 + lift),
            (cx - 36.0, 296.0 + lift),
            (cx - 44.0, sy + 8.0),
        ],
        mail,
    );
    for row in 0..3u32 {
        for i in 0..10u32 {
            let x = cx - 30.0 + i as f32 * 6.6 + (row % 2) as f32 * 3.0;
            p.circle_stroke(
                at(x, 283.0 + row as f32 * 5.0 + lift),
                2.4,
                Stroke::new(0.8, rgb(84, 90, 104)),
            );
        }
    }
    poly(
        &[
            (cx - 20.0, sy - 6.0),
            (cx + 20.0, sy - 6.0),
            (cx + 24.0, 290.0 + lift),
            (cx - 24.0, 290.0 + lift),
        ],
        tabard,
    );
    p.circle_stroke(
        at(cx, sy + 24.0),
        11.0,
        Stroke::new(3.0, rgb(232, 196, 100)),
    );
    rect(
        cx - 37.0,
        258.0 + lift,
        cx + 37.0,
        268.0 + lift,
        2.0,
        leather,
    );
    rect(
        cx - 6.0,
        256.0 + lift,
        cx + 6.0,
        270.0 + lift,
        2.0,
        rgb(232, 196, 100),
    );

    // The spear he leans on.
    let spear = 216.0;
    limb(
        at(spear, 118.0 + lift),
        at(spear - 2.0, 350.0 + lift),
        7.0,
        rgb(128, 90, 56),
    );
    poly(
        &[
            (spear, 82.0 + lift),
            (spear + 10.0, 108.0 + lift),
            (spear, 122.0 + lift),
            (spear - 10.0, 108.0 + lift),
        ],
        steel,
    );
    p.line_segment(
        [at(spear, 90.0 + lift), at(spear, 118.0 + lift)],
        Stroke::new(1.5, rgb(120, 130, 146)),
    );

    // Arms: both hands on the shaft.
    for (shoulder_x, elbow, hand) in [
        (
            cx + 36.0,
            (cx + 62.0, sy + 40.0),
            (spear - 1.0, 226.0 + lift),
        ),
        (
            cx - 36.0,
            (cx - 36.0, sy + 58.0),
            (spear - 2.0, 254.0 + lift),
        ),
    ] {
        limb(
            at(shoulder_x, sy + 8.0),
            at(elbow.0, elbow.1),
            24.0,
            rgb(70, 76, 90),
        );
        limb(
            at(elbow.0, elbow.1),
            at(hand.0, hand.1),
            20.0,
            rgb(70, 76, 90),
        );
        limb(at(shoulder_x, sy + 8.0), at(elbow.0, elbow.1), 20.0, mail);
        limb(at(elbow.0, elbow.1), at(hand.0, hand.1), 17.0, mail);
        limb(
            at(lerp(elbow.0, hand.0, 0.68), lerp(elbow.1, hand.1, 0.68)),
            at(lerp(elbow.0, hand.0, 0.8), lerp(elbow.1, hand.1, 0.8)),
            19.0,
            leather,
        );
        p.circle_filled(at(hand.0, hand.1), 10.0, skin);
    }

    // Head.
    let hx = cx + 4.0 * asleep;
    let hy = 172.0 + nod + lift;
    for side in [-1.0_f32, 1.0] {
        p.circle_filled(at(hx + side * 30.0, hy + 2.0), 7.0, skin_dark);
    }
    p.circle_filled(at(hx, hy), 30.0, skin);
    // Stubble and chin.
    p.add(Shape::ellipse_filled(
        at(hx, hy + 15.0),
        vec2(22.0, 14.0),
        rgba(96, 70, 60, 0.35),
    ));
    for side in [-1.0_f32, 1.0] {
        let e = at(hx + side * 12.0, hy - 3.0);
        if wake > 0.5 {
            p.circle_filled(e, 7.0, Color32::WHITE);
            p.circle_filled(e, 2.6, rgb(30, 22, 20));
        } else {
            // The lids come down as he drifts off.
            let open = (1.0 - drowsy) * 4.6;
            if open > 0.8 {
                p.add(Shape::ellipse_filled(e, vec2(5.0, open), Color32::WHITE));
                p.circle_filled(e, open.min(2.6), rgb(30, 22, 20));
            } else {
                p.add(Shape::line(
                    vec![e + vec2(-6.0, 0.0), e + vec2(0.0, 3.0), e + vec2(6.0, 0.0)],
                    Stroke::new(2.2, rgb(70, 40, 30)),
                ));
            }
        }
    }
    p.add(Shape::ellipse_filled(
        at(hx, hy + 6.0),
        vec2(6.0, 7.0),
        skin_dark,
    ));
    let mouth = at(hx, hy + 19.0);
    if t > T_SNORE && wake < 0.5 {
        let r = 3.0 + 2.5 * (0.5 + 0.5 * (t * 2.6).sin());
        p.add(Shape::ellipse_filled(
            mouth,
            vec2(r, r * 1.1),
            rgb(80, 30, 30),
        ));
    } else {
        p.line_segment(
            [mouth - vec2(8.0, 0.0), mouth + vec2(8.0, 0.0)],
            Stroke::new(2.4, rgb(110, 52, 44)),
        );
    }
    // The helmet, which slides down over his eyes.
    let brim = hy - 18.0 + 17.0 * slid;
    let dome = |dx: f32, dy: f32| (hx + dx, brim + dy);
    poly(
        &[
            dome(-30.0, 0.0),
            dome(-27.0, -14.0),
            dome(-17.0, -26.0),
            dome(0.0, -32.0),
            dome(17.0, -26.0),
            dome(27.0, -14.0),
            dome(30.0, 0.0),
        ],
        steel,
    );
    rect(
        hx - 40.0,
        brim - 3.0,
        hx + 40.0,
        brim + 5.0,
        4.0,
        rgb(146, 156, 172),
    );
    p.line_segment(
        [at(hx, brim - 32.0), at(hx, brim - 3.0)],
        Stroke::new(3.0, rgb(146, 156, 172)),
    );
    p.circle_filled(at(hx, brim - 33.0), 3.5, rgb(146, 156, 172));

    // ---- the sheep
    let walk = smooth((t - T_SHEEP) / (T_BAA - T_SHEEP - 0.1));
    if t > T_SHEEP {
        let x = lerp(700.0, 288.0, walk);
        let bob = if walk < 0.999 {
            (t * 14.0).sin().abs() * 3.0
        } else {
            0.0
        };
        let y = 322.0 - bob;
        let leg = rgb(52, 44, 44);
        for (i, dx) in [-22.0_f32, -8.0, 14.0, 28.0].iter().enumerate() {
            let swing = if walk < 0.999 {
                (t * 14.0 + i as f32 * 1.7).sin() * 4.0
            } else {
                0.0
            };
            limb(at(x + dx, y + 10.0), at(x + dx + swing, 349.0), 6.0, leg);
        }
        let wool = rgb(232, 228, 216);
        p.add(Shape::ellipse_filled(
            at(x + 4.0, y),
            vec2(36.0, 24.0),
            wool,
        ));
        for i in 0..11u32 {
            let a = i as f32 / 11.0 * std::f32::consts::TAU;
            p.circle_filled(at(x + 4.0 + a.cos() * 31.0, y + a.sin() * 20.0), 11.0, wool);
        }
        let crane = smooth((t - T_BAA + 0.15) / 0.2);
        let hx = x - 36.0 - 6.0 * crane;
        let hy = y - 14.0 - 16.0 * crane;
        limb(at(x - 24.0, y - 6.0), at(hx + 4.0, hy + 4.0), 17.0, wool);
        p.add(Shape::ellipse_filled(
            at(hx - 4.0, hy),
            vec2(15.0, 11.0),
            leg,
        ));
        p.add(Shape::ellipse_filled(
            at(hx + 7.0, hy - 9.0),
            vec2(9.0, 4.0),
            leg,
        ));
        p.circle_filled(at(hx - 4.0, hy - 3.0), 3.2, Color32::WHITE);
        p.circle_filled(at(hx - 5.0, hy - 3.0), 1.5, Color32::BLACK);
        p.circle_filled(at(hx + 1.0, hy - 11.0), 8.0, wool);
        if (T_BAA..T_BAA + 1.0).contains(&t) {
            p.add(Shape::ellipse_filled(
                at(hx - 15.0, hy + 6.0),
                vec2(5.0, 4.0),
                rgb(130, 50, 50),
            ));
            let pop = 1.0 + 0.5 * (1.0 - smooth((t - T_BAA) / 0.2));
            p.text(
                at(x - 30.0, y - 76.0),
                Align2::CENTER_CENTER,
                "BAA!",
                FontId::proportional(30.0 * pop),
                Color32::WHITE,
            );
        }
    }

    // ---- the snores, which drift across and become the name
    let title_x = 440.0;
    let title_y = 82.0;
    let step = 58.0;
    for (i, ch) in NAME.chars().enumerate() {
        let n = i as f32;
        let begin = T_SNORE + n * 0.27;
        if t < begin {
            continue;
        }
        let f = ((t - begin) / 1.2).clamp(0.0, 1.0);
        let e = smooth(f);
        let from = pos2(cx + 26.0, 170.0);
        let to = pos2(title_x + (n - 2.5) * step, title_y);
        let here = o + vec2(
            lerp(from.x, to.x, e) + (f * 9.0).sin() * 9.0 * (1.0 - e),
            lerp(from.y, to.y, e) - (f * std::f32::consts::PI).sin() * 46.0,
        );
        let turn = smooth((f - 0.75) / 0.25);
        let size = lerp(18.0, 62.0, e);
        if turn < 1.0 {
            p.text(
                here,
                Align2::CENTER_CENTER,
                "Z",
                FontId::proportional(size),
                rgba(190, 214, 255, 1.0 - turn),
            );
        }
        if turn > 0.0 {
            p.text(
                here + vec2(2.0, 3.0),
                Align2::CENTER_CENTER,
                ch,
                FontId::proportional(size),
                rgba(4, 8, 24, 0.7 * turn),
            );
            p.text(
                here,
                Align2::CENTER_CENTER,
                ch,
                FontId::proportional(size),
                rgba(250, 210, 40, turn),
            );
        }
    }
    let settled = T_SNORE + 5.0 * 0.27 + 1.2;
    let rule = smooth((t - settled + 0.1) / 0.5) * 165.0;
    if rule > 0.0 {
        p.line_segment(
            [at(title_x - rule, 122.0), at(title_x + rule, 122.0)],
            Stroke::new(2.0, rgb(250, 210, 40)),
        );
    }
    let tag = TAGLINE
        .split(' ')
        .map(|w| w.chars().map(String::from).collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("   ");
    p.text(
        at(title_x, 142.0),
        Align2::CENTER_CENTER,
        tag,
        FontId::proportional(19.0),
        rgba(230, 236, 250, smooth((t - settled) / 0.5)),
    );
    p.text(
        at(title_x, 174.0),
        Align2::CENTER_CENTER,
        QUIP,
        FontId::proportional(17.0),
        rgba(178, 204, 240, smooth((t - T_BAA - 0.8) / 0.4)),
    );
}
