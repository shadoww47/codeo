//! Kryo: an original, anime-style assistant face drawn with the egui painter (no image files), plus the voice assistant page.

use super::*;
use egui::{pos2, Color32, Stroke};

#[derive(Clone, Copy, PartialEq)]
pub enum Mood {
    Idle,
    Listening,
    Speaking,
    Thinking,
    Oops,
}

fn ellipse(c: egui::Pos2, rx: f32, ry: f32) -> Vec<egui::Pos2> {
    (0..28).map(|i| {
        let a = i as f32 / 28.0 * std::f32::consts::TAU;
        pos2(c.x + rx * a.cos(), c.y + ry * a.sin())
    }).collect()
}

/// Draws Kryo in a square of `size` px. `t` is the animation clock in seconds (pass 0 for a still pose).
pub fn avatar(ui: &mut egui::Ui, size: f32, mood: Mood, t: f64, p: Pal) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    let pt = ui.painter();
    let u = size / 100.0;
    let at = |x: f32, y: f32| pos2(rect.left() + x * u, rect.top() + y * u);
    let tt = t as f32;
    // orb + pulsing ring (Jarvis style)
    let active = mood != Mood::Idle;
    let pulse = if active { 1.0 + 0.04 * (tt * 5.0).sin() } else { 1.0 };
    pt.circle_filled(at(50.0, 50.0), 49.0 * u, Color32::from_rgb(10, 4, 8));
    pt.circle_stroke(at(50.0, 50.0), 48.0 * u * pulse, Stroke::new((2.0 * u).max(1.0), if mood == Mood::Oops { p.red } else { p.accent }));
    if active {
        pt.circle_stroke(at(50.0, 50.0), 44.0 * u, Stroke::new((1.0 * u).max(0.6), dk(p.accent, 0.5)));
    }
    let hair = Color32::from_rgb(34, 22, 58);
    let hair_hi = Color32::from_rgb(70, 50, 110);
    let skin = Color32::from_rgb(255, 228, 214);
    // twin tails
    for sx in [-1.0_f32, 1.0] {
        let sway = if active { 2.0 * (tt * 3.0 + sx).sin() } else { 0.0 };
        pt.add(egui::Shape::convex_polygon(ellipse(at(50.0 + sx * 33.0 + sway, 66.0), 9.0 * u, 22.0 * u), hair, Stroke::NONE));
    }
    // back hair + face
    pt.add(egui::Shape::convex_polygon(ellipse(at(50.0, 46.0), 30.0 * u, 31.0 * u), hair, Stroke::NONE));
    pt.add(egui::Shape::convex_polygon(ellipse(at(50.0, 55.0), 24.0 * u, 25.0 * u), skin, Stroke::NONE));
    // bangs: three soft points + side locks
    for (x0, x1, y1) in [(26.0_f32, 42.0, 50.0), (38.0, 58.0, 46.0), (54.0, 74.0, 50.0)] {
        pt.add(egui::Shape::convex_polygon(vec![at(x0, 28.0), at(x1 + 6.0, 27.0), at((x0 + x1) / 2.0 + 2.0, y1)], hair, Stroke::NONE));
    }
    pt.add(egui::Shape::convex_polygon(ellipse(at(50.0, 30.0), 28.0 * u, 7.0 * u), hair, Stroke::NONE));
    pt.add(egui::Shape::convex_polygon(ellipse(at(38.0, 28.0), 9.0 * u, 2.5 * u), hair_hi, Stroke::NONE));
    // ribbon in the accent colour
    for sx in [-1.0_f32, 1.0] {
        pt.add(egui::Shape::convex_polygon(vec![at(70.0, 30.0), at(70.0 + sx * 9.0 + 9.0, 24.0), at(70.0 + sx * 9.0 + 9.0, 36.0)], p.accent, Stroke::NONE));
    }
    pt.circle_filled(at(70.0, 30.0), 3.0 * u, dk(p.accent, 0.7));
    // eyes (blink every ~4 s while animating)
    let blink = active && ((tt % 4.0) > 3.85);
    let (eye_ry, look) = match mood {
        Mood::Thinking => (7.5, (tt * 1.5).sin() * 1.5),
        Mood::Oops => (6.0, 0.0),
        _ => (9.0, 0.0),
    };
    for ex in [38.0_f32, 62.0] {
        let ry = if blink { 1.0 } else { eye_ry };
        let c = at(ex, 56.0);
        pt.add(egui::Shape::convex_polygon(ellipse(c, 6.5 * u, ry * u), Color32::from_rgb(40, 20, 40), Stroke::NONE));
        if !blink {
            pt.add(egui::Shape::convex_polygon(ellipse(at(ex + look, 57.0), 5.0 * u, (ry - 1.5).max(1.0) * u), p.accent, Stroke::NONE));
            pt.circle_filled(at(ex - 2.0 + look, 53.0), 2.0 * u, Color32::WHITE);
            pt.circle_filled(at(ex + 2.0 + look, 60.0), 1.0 * u, Color32::from_rgba_unmultiplied(255, 255, 255, 200));
        }
        pt.line_segment([at(ex - 7.0, 47.0), at(ex + 7.0, if mood == Mood::Oops { 49.0 } else { 46.0 })], Stroke::new((1.6 * u).max(0.8), hair));
    }
    // blush
    for bx in [30.0_f32, 70.0] {
        pt.add(egui::Shape::convex_polygon(ellipse(at(bx, 66.0), 5.0 * u, 2.6 * u), Color32::from_rgba_unmultiplied(255, 120, 140, 110), Stroke::NONE));
    }
    // mouth
    let m = at(50.0, 71.0);
    match mood {
        Mood::Speaking => {
            let open = 1.5 + 2.5 * (tt * 11.0).sin().abs();
            pt.add(egui::Shape::convex_polygon(ellipse(m, 3.5 * u, open * u), Color32::from_rgb(150, 40, 60), Stroke::NONE));
        }
        Mood::Oops => {
            pt.line_segment([at(45.0, 72.0), at(55.0, 72.0)], Stroke::new((1.4 * u).max(0.8), Color32::from_rgb(150, 40, 60)));
        }
        _ => {
            let pts: Vec<egui::Pos2> = (0..=8).map(|i| {
                let x = 44.0 + i as f32 * 1.5;
                let y = 70.0 + 2.5 * (1.0 - ((i as f32 - 4.0) / 4.0).powi(2));
                at(x, y)
            }).collect();
            pt.add(egui::Shape::line(pts, Stroke::new((1.4 * u).max(0.8), Color32::from_rgb(150, 40, 60))));
        }
    }
    resp
}

impl KryptxApp {
    fn kryo_mood(&self) -> Mood {
        if self.x.kryo_speaking_until.map_or(false, |t| t > std::time::Instant::now()) {
            Mood::Speaking
        } else if self.x.kryo_listening {
            Mood::Listening
        } else if self.busy {
            Mood::Thinking
        } else if self.lines.last().map_or(false, |l| l.kind == Kind::Error) {
            Mood::Oops
        } else {
            Mood::Idle
        }
    }

    /// Reads text aloud (markdown and code removed) and animates her mouth for roughly as long as it takes.
    pub(crate) fn kryo_say(&mut self, text: &str) {
        let t = crate::voice::speech_text(text, 600);
        if t.is_empty() {
            return;
        }
        let secs = (t.chars().count() as f32 / 13.0).clamp(1.5, 60.0);
        self.x.kryo_speaking_until = Some(std::time::Instant::now() + std::time::Duration::from_secs_f32(secs));
        std::thread::spawn(move || {
            crate::android_perm::speak(&t);
        });
    }

    /// An order typed on the Kryo page or heard by the microphone.
    pub(crate) fn kryo_order(&mut self, ctx: &egui::Context, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.x.kryo_heard = text.to_string();
        self.x.keep_kryo = true;
        self.input = format!("kryo {text}");
        self.submit(ctx);
    }

    pub(crate) fn kryo_listen(&mut self, ctx: &egui::Context) {
        if self.x.kryo_listening || !crate::android_perm::can_listen() {
            return;
        }
        self.x.kryo_listening = true;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = crate::android_perm::listen(10);
            let _ = tx.send(Msg::Heard(r));
            ctx.request_repaint();
        });
    }

    pub(super) fn page_kryo(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let ctx = ui.ctx().clone();
        let mood = self.kryo_mood();
        let t = if mood == Mood::Idle { 0.0 } else { ui.input(|i| i.time) };
        if mood != Mood::Idle {
            ctx.request_repaint_after(std::time::Duration::from_millis(if self.cfg.battery_saver { 160 } else { 70 }));
        }
        let can_listen = crate::android_perm::can_listen();
        let mut order: Option<String> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(8.0);
                let size = (ui.available_width() * 0.62).clamp(150.0, 260.0);
                if avatar(ui, size, mood, t, p).clicked() && can_listen {
                    self.kryo_listen(&ctx);
                }
                let status = match mood {
                    Mood::Listening => "Listening…",
                    Mood::Speaking => "Speaking…",
                    Mood::Thinking => "Thinking…",
                    Mood::Oops => "Oops, something went wrong",
                    Mood::Idle => "Ready",
                };
                ui.label(RichText::new("Kryo").size(22.0).strong().color(p.accent));
                ui.label(RichText::new(status).color(p.gold));
                let hour = chats::local_hour();
                let hello = if !self.x.kryo_heard.is_empty() {
                    format!("You said: \"{}\"", self.x.kryo_heard)
                } else if hour < 5 {
                    "It's late, ne~ Want me to help with something?".to_string()
                } else if hour < 12 {
                    "Good morning! What shall we reverse today?".to_string()
                } else if hour < 18 {
                    "Hello! Give me an order and I'll do it.".to_string()
                } else {
                    "Good evening! Ready when you are.".to_string()
                };
                ui.add(egui::Label::new(RichText::new(hello).size(15.0).color(p.cream)).wrap());
            });
            ui.add_space(8.0);
            let last = self.last_answer();
            if !last.is_empty() {
                egui::Frame::none().fill(p.card).stroke(ol(p)).rounding(Rounding::same(14.0)).inner_margin(egui::Margin::same(10.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(crate::util::short(&last.replace('\n', " "), 420)).size(14.0).color(p.cream)).wrap());
                });
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if can_listen {
                    if ui.add(egui::Button::new(RichText::new(if self.x.kryo_listening { "Listening…" } else { "Talk" }).strong().color(Color32::BLACK)).fill(p.accent).rounding(Rounding::same(18.0))).clicked() {
                        self.kryo_listen(&ctx);
                    }
                }
                if ui.button("Read last reply").clicked() {
                    let t = self.last_answer();
                    self.kryo_say(&t);
                }
                if ui.button("Hush").clicked() {
                    crate::android_perm::stop_speaking();
                    self.x.kryo_speaking_until = None;
                }
            });
            if !can_listen {
                ui.label(RichText::new("Android does not let a Rust-only app use the microphone for speech recognition, so on the phone Kryo listens to typed orders and speaks her answers. The Windows app has the microphone.").small().color(p.dim));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 70.0).max(80.0);
                let r = ui.add(egui::TextEdit::singleline(&mut self.x.kryo_input).hint_text("Give Kryo an order…").desired_width(w));
                let go = ui.add(egui::Button::new("Go").fill(p.accent)).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if go && !self.x.kryo_input.trim().is_empty() {
                    order = Some(std::mem::take(&mut self.x.kryo_input));
                }
            });
            ui.add_space(6.0);
            if ui.checkbox(&mut self.cfg.kryo_speak, "Speak every reply aloud").changed() {
                self.persist();
            }
            if ui.checkbox(&mut self.cfg.kryo_persona, "Cute Kryo tone in replies").changed() {
                self.persist();
            }
            if ui.checkbox(&mut self.cfg.kryo_orders, "Understand orders (\"hey Kryo, open files\")").changed() {
                self.persist();
            }
            egui::CollapsingHeader::new(RichText::new("Things you can say").color(p.gold)).show(ui, |ui| {
                for l in ["open files / settings / tools / projects / skills", "new chat · clear chat · retry · stop", "analyze this file · clean up this script", "hidden strings · find secrets · show manifest", "attach my screenshot · offline mode · export report", "read that again · be quiet", "anything else is sent to the AI as a question"] {
                    ui.label(RichText::new(l).small().color(p.dim));
                }
            });
        });
        if let Some(o) = order {
            self.kryo_order(&ctx, &o);
        }
    }
}
