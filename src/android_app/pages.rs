//! Drawer menu and the non-chat pages of Kryptx.

use super::{dk, field, ol, KryptxApp, Kind, Page, HELP, VERSION};
use crate::{ai_bridge, calc, chats, config, diff, legal, tools, usage};
use egui::{Color32, RichText};
use std::path::PathBuf;

fn size_label(n: u64) -> String {
    match n {
        0..=1023 => format!("{n} B"),
        1024..=1048575 => format!("{:.1} KB", n as f64 / 1024.0),
        _ => format!("{:.1} MB", n as f64 / 1048576.0),
    }
}

/// Minimal Markdown: headings, bullets, **bold** markers stripped.
fn md(ui: &mut egui::Ui, text: &str, accent: Color32) {
    for l in text.lines() {
        let t = l.trim_end();
        if t.is_empty() {
            ui.add_space(4.0);
        } else if let Some(h) = t.strip_prefix("### ").or_else(|| t.strip_prefix("## ")).or_else(|| t.strip_prefix("# ")) {
            ui.add_space(6.0);
            ui.label(RichText::new(h.replace("**", "")).strong().size(16.0).color(accent));
        } else if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            ui.add(egui::Label::new(format!("•  {}", b.replace("**", ""))).wrap());
        } else {
            ui.add(egui::Label::new(t.replace("**", "")).wrap());
        }
    }
}

impl KryptxApp {
    pub(super) fn drawer_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        ui.label(RichText::new("{ ||| }  Kryptx").strong().size(20.0).color(p.accent));
        ui.label(RichText::new(format!("v{VERSION} · AI reverse-engineering terminal")).small().color(p.dim));
        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            const GROUPS: [(&str, &[Page]); 4] = [
                ("Work", &[Page::Home, Page::Chat, Page::Chats, Page::Files, Page::Outputs, Page::Projects]),
                ("Analyze", &[Page::Tools, Page::Compare, Page::Scripts]),
                ("AI", &[Page::Skills, Page::Notes, Page::Prompts, Page::Usage]),
                ("App", &[Page::Settings, Page::Help, Page::About, Page::Terms]),
            ];
            for (gname, pages) in GROUPS {
                let has_cur = pages.contains(&self.page) || (self.page == Page::Viewer && gname == "Analyze");
                egui::CollapsingHeader::new(RichText::new(gname).strong().size(15.0).color(p.gold)).id_salt(("grp", gname)).default_open(has_cur || gname == "Work").show(ui, |ui| {
                    for page in pages.iter().copied() {
                        let name = Page::ALL.iter().find(|(q, _)| *q == page).map(|(_, n)| *n).unwrap_or("");
                        let label = if page == Page::Settings && self.release.is_some() { format!("{name}  (new)") } else { name.to_string() };
                        let r = ui.add_sized([ui.available_width(), 36.0], egui::SelectableLabel::new(self.page == page, RichText::new(label).size(16.0)));
                        if r.clicked() {
                            self.page = page;
                            self.drawer = false;
                        }
                    }
                });
            }
            ui.separator();
            if ui.add_sized([ui.available_width(), 38.0], egui::Button::new("+  New chat").fill(p.accent)).clicked() {
                self.new_chat();
                self.page = Page::Chat;
                self.drawer = false;
            }
            if self.release.is_some() {
                ui.add_space(6.0);
                if ui.add_sized([ui.available_width(), 34.0], egui::Button::new(RichText::new("Update available").color(Color32::BLACK)).fill(p.green)).clicked() {
                    self.page = Page::Settings;
                    self.drawer = false;
                }
            }
        });
    }

    // ---------------- Home ----------------
    pub(super) fn page_home(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                super::logo(ui, 44.0, p);
                ui.label(RichText::new("Kryptx").strong().size(28.0).color(p.accent));
            });
            ui.label(RichText::new("Decrypt Lua. Reverse engineer anything.").color(p.dim));
            ui.add_space(10.0);

            if !self.cfg.guide_done {
                let key_ok = !self.cfg.api_key.is_empty() || matches!(self.cfg.provider.as_str(), "custom" | "ollama" | "lmstudio" | "llamacpp");
                egui::Frame::none().fill(p.card).stroke(egui::Stroke::new(1.0_f32, p.accent)).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Get started in 3 steps").strong().color(p.accent));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if key_ok { "1. AI key: done" } else { "1. Add an AI key (or pick a local model)" }).color(if key_ok { p.green } else { p.cream }));
                        if !key_ok && ui.small_button("Settings").clicked() {
                            self.page = Page::Settings;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if self.all_files { "2. Storage access: done" } else { "2. Allow all-files access" }).color(if self.all_files { p.green } else { p.cream }));
                        if !self.all_files && ui.small_button("Grant").clicked() {
                            crate::android_perm::request_all_files_access();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if self.file.is_some() { "3. File attached: done" } else { "3. Attach a Lua / APK file and ask" }).color(if self.file.is_some() { p.green } else { p.cream }));
                        if self.file.is_none() && ui.small_button("Files").clicked() {
                            self.page = Page::Files;
                        }
                    });
                    if ui.small_button("Hide this guide").clicked() {
                        self.cfg.guide_done = true;
                        self.persist();
                    }
                });
                ui.add_space(8.0);
            }

            if !self.integ_warn.is_empty() {
                egui::Frame::none().fill(dk(p.red, 0.25)).stroke(egui::Stroke::new(1.0_f32, p.red)).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
                    ui.label(RichText::new("Integrity warning").strong().color(p.red));
                    ui.label(&self.integ_warn);
                    ui.horizontal(|ui| {
                        if ui.button("Trust this key").clicked() {
                            self.cfg.signer_pin.clear();
                            self.integ_warn.clear();
                            self.persist();
                        }
                        if ui.button("Open releases").clicked() {
                            crate::android_perm::open_url(&format!("https://github.com/{}/releases", self.cfg.repo));
                        }
                    });
                });
                ui.add_space(8.0);
            }

            if let Some(r) = self.release.clone() {
                egui::Frame::none().fill(p.card).stroke(ol(p)).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
                    let _ = &r;
                    self.update_card(ui, ctx);
                });
                ui.add_space(8.0);
            }

            ui.horizontal_wrapped(|ui| {
                if ui.add(egui::Button::new("+ New chat").fill(p.accent)).clicked() {
                    self.new_chat();
                    self.page = Page::Chat;
                }
                if ui.button("Continue chat").clicked() {
                    self.page = Page::Chat;
                }
                if ui.button("Files").clicked() {
                    self.page = Page::Files;
                }
                if ui.button("Tools").clicked() {
                    self.page = Page::Tools;
                }
            });
            ui.add_space(10.0);

            egui::Frame::none().fill(p.card).stroke(ol(p)).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let key_ok = !self.cfg.api_key.is_empty() || matches!(self.cfg.provider.as_str(), "custom" | "ollama" | "lmstudio" | "llamacpp");
                ui.label(format!("AI: {} · {}", self.cfg.provider, crate::util::short(&self.cfg.model, 30)));
                if self.cfg.offline {
                    ui.label(RichText::new("Offline mode is on").color(p.gold));
                } else if !key_ok {
                    ui.label(RichText::new("API key missing - open Settings").color(p.red));
                }
                let d = self.usage.day(&usage::today());
                if ui.add(egui::Label::new(RichText::new(format!("{} tokens today · {} requests", usage::human(d.tokens()), d.reqs)).small().color(p.dim)).sense(egui::Sense::click())).clicked() {
                    self.page = Page::Usage;
                }
                ui.label(format!("File: {}", match (self.file.as_ref(), self.extra.len()) { (None, _) => "none".to_string(), (Some(f), 0) => f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), (Some(f), n) => format!("{} +{n}", f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()) }));
                if !self.all_files {
                    ui.label(RichText::new("All-files access is off, so APK/Lua files in /sdcard stay hidden.").small().color(p.gold));
                    if ui.button("Grant access").clicked() {
                        crate::android_perm::request_all_files_access();
                    }
                }
            });

            if !self.cfg.recent.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new("Recent files").strong().color(p.gold));
                for r in self.cfg.recent.clone().into_iter().take(4) {
                    let name = std::path::Path::new(&r).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(r.clone());
                    if ui.link(name).on_hover_text(&r).clicked() {
                        self.open_file(PathBuf::from(&r));
                    }
                }
            }

            ui.add_space(8.0);
            egui::CollapsingHeader::new(RichText::new("Quick tasks").strong().color(p.gold)).default_open(false).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (name, prompt) in super::extras::PRESETS {
                        if ui.button(*name).clicked() {
                            self.input = (*prompt).to_string();
                            self.page = Page::Chat;
                        }
                    }
                });
            });
            egui::CollapsingHeader::new(RichText::new("Diagnostics").color(p.dim)).default_open(false).show(ui, |ui| {
                let (t, b, k) = self.inset;
                ui.label(RichText::new(format!("Engine: {}", ai_bridge::runtime_name())).small().color(p.dim));
                ui.label(RichText::new(format!("screen: top {t:.0} · bottom {b:.0} · keyboard {k:.0} · adjust {:+.0}/{:+.0}", self.cfg.adj_top, self.cfg.adj_bottom)).small().color(p.dim));
                ui.label(RichText::new(crate::android_perm::insets_debug()).small().color(p.dim));
            });
            ui.add_space(28.0);
            let _ = ctx;
        });
    }

    // ---------------- Saved chats ----------------
    pub(super) fn page_chats(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let list = chats::list();
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new("+ New chat").fill(p.accent)).clicked() {
                self.new_chat();
                self.page = Page::Chat;
            }
            if !list.is_empty() && ui.button("Delete all").clicked() {
                chats::delete_all();
                self.new_chat();
            }
        });
        ui.separator();
        if list.is_empty() {
            ui.label(RichText::new("No saved chats yet. Chats are saved automatically after your first message.").color(p.dim));
        }
        let mut open = None;
        let mut del = None;
        let mut exp: Option<String> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for m in &list {
                egui::Frame::none().fill(p.card).stroke(ol(p)).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let cur = m.id == self.chat_id;
                    let title = if m.title.is_empty() { "Untitled".to_string() } else { m.title.clone() };
                    ui.label(RichText::new(title).strong().color(if cur { p.accent } else { p.cream }));
                    ui.label(RichText::new(format!("{}{}", chats::ago(m.updated), if cur { " · current" } else { "" })).small().color(p.dim));
                    ui.horizontal(|ui| {
                        if ui.button("Open").clicked() {
                            open = Some(m.id.clone());
                        }
                        if ui.button("Export").clicked() {
                            exp = Some(m.id.clone());
                        }
                        if ui.button("Delete").clicked() {
                            del = Some(m.id.clone());
                        }
                    });
                });
            }
        });
        if let Some(id) = exp {
            if let Some(c) = chats::load(&id) {
                let rows: Vec<(u8, String)> = c.lines.iter().map(|l| (l.k, l.t.clone())).collect();
                let msg = match super::export_md(&c.title, &c.id, &rows) {
                    Ok(pb) => format!("exported {}", pb.display()),
                    Err(e) => format!("! export failed: {e}"),
                };
                self.push(Kind::Info, &msg);
                self.page = Page::Chat;
            }
        }
        if let Some(id) = open {
            if id == self.chat_id || self.load_chat(&id) {
                self.page = Page::Chat;
            }
        }
        if let Some(id) = del {
            chats::delete(&id);
            if id == self.chat_id {
                self.chat_id.clear();
                self.new_chat();
            }
        }
    }

    // ---------------- Files ----------------
    pub(super) fn page_files(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        if !self.all_files {
            ui.label(RichText::new("All files access is OFF - Android hides /sdcard, so .apk/.lua files will not show.").color(p.gold));
            ui.horizontal_wrapped(|ui| {
                if ui.add(egui::Button::new("Grant access").fill(p.accent)).clicked() {
                    let ok = crate::android_perm::request_all_files_access();
                    if !ok {
                        self.push(Kind::Info, "open Settings > Apps > Kryptx > Permissions > Files > All files");
                    }
                }
                if ui.button("I granted it").clicked() {
                    self.all_files = crate::android_perm::has_all_files_access();
                }
            });
        }
        let ctx = ui.ctx().clone();
        self.delete_bar(ui);
        let private = config::data_dir().display().to_string();
        let sandbox = config::sandbox_dir().display().to_string();
        let output = config::export_dir().display().to_string();
        ui.horizontal_wrapped(|ui| {
            let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
            let (dl, docs) = (format!("{home}/Downloads"), format!("{home}/Documents"));
            let places: Vec<(&str, &str)> = if cfg!(target_os = "android") {
                vec![("Download", "/sdcard/Download"), ("Documents", "/sdcard/Documents"), ("sdcard", "/sdcard"), ("Sandbox", sandbox.as_str()), ("Output", output.as_str()), ("Private", private.as_str())]
            } else {
                vec![("Downloads", dl.as_str()), ("Documents", docs.as_str()), ("Home", home.as_str()), ("Sandbox", sandbox.as_str()), ("Output", output.as_str()), ("Data", private.as_str())]
            };
            for (label, path) in places {
                if ui.button(label).clicked() {
                    self.dir = PathBuf::from(path);
                    self.path_edit = path.to_string();
                }
            }
        });
        ui.horizontal(|ui| {
            if ui.button("..").clicked() {
                if let Some(par) = self.dir.parent() {
                    self.dir = par.to_path_buf();
                    self.path_edit = self.dir.display().to_string();
                }
            }
            let r = field(ui, &mut self.path_edit, "path", false, 1, true);
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let pb = PathBuf::from(self.path_edit.trim());
                if pb.is_dir() {
                    self.dir = pb;
                } else if pb.is_file() {
                    self.open_file(pb);
                }
            }
        });
        let mut paste = false;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.fsearch).hint_text("search").desired_width(130.0));
            ui.menu_button("Actions", |ui| {
                if ui.button("Attach whole folder").clicked() {
                    let d = self.dir.clone();
                    self.attach_folder(&d);
                    ui.close_menu();
                }
                if ui.button("Paste code as a file").clicked() {
                    paste = true;
                    ui.close_menu();
                }
                if !self.attached().is_empty() && ui.button(format!("Detach all ({})", self.attached().len())).clicked() {
                    self.detach_all();
                    ui.close_menu();
                }
                ui.checkbox(&mut self.only_interesting, "Only APK/Lua/DEX/SO/ZIP");
            });
        });
        if paste {
            match crate::android_perm::clipboard_text() {
                Some(t) if !t.trim().is_empty() => {
                    let dir = config::sandbox_dir().join("inputs");
                    let _ = std::fs::create_dir_all(&dir);
                    let dest = dir.join(format!("pasted_{}.lua", chats::now()));
                    match std::fs::write(&dest, t) {
                        Ok(_) => self.open_file(dest),
                        Err(e) => self.push(Kind::Error, &format!("! {e}")),
                    }
                }
                _ => self.push(Kind::Error, "! clipboard is empty"),
            }
        }
        ui.separator();
        let mut go: Option<(PathBuf, bool)> = None;
        let mut add: Option<PathBuf> = None;
        let mut act: Option<(char, PathBuf)> = None;
        let dir_now = self.dir.clone();
        match self.cached_list(&dir_now) {
            Err(e) => {
                ui.colored_label(p.red, e);
            }
            Ok(list) => {
                let q = self.fsearch.to_lowercase();
                let shown = list.iter().filter(|e| (!self.only_interesting || e.is_dir || matches!(e.badge, "APK" | "LUA" | "DEX" | "SO" | "ZIP")) && (q.is_empty() || e.name.to_lowercase().contains(&q))).count();
                if shown == 0 {
                    let msg = if list.is_empty() { "This folder is empty or Android hides it. Grant All files access, or use 'Paste code as a file'." } else { "No APK/Lua/DEX/SO/ZIP files here. Untick the filter to see everything." };
                    ui.label(RichText::new(msg).color(p.gold));
                    if !list.is_empty() && self.only_interesting && ui.button("Show all files").clicked() {
                        self.only_interesting = false;
                    }
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for e in list.into_iter().filter(|e| (!self.only_interesting || e.is_dir || matches!(e.badge, "APK" | "LUA" | "DEX" | "SO" | "ZIP")) && (q.is_empty() || e.name.to_lowercase().contains(&q))) {
                        ui.horizontal(|ui| {
                            let col = match e.badge { "DIR" => Color32::from_rgb(0x58, 0x65, 0xF2), "LUA" => p.accent, "APK" => p.green, "SO" => p.gold, _ => p.dim };
                            ui.label(RichText::new(format!(" {} ", e.badge)).small().strong().background_color(col).color(Color32::BLACK));
                            if ui.link(&e.name).clicked() {
                                go = Some((e.path.clone(), e.is_dir));
                            }
                            if !e.is_dir {
                                ui.menu_button("⋯", |ui| {
                                    if ui.button("Add to this chat").clicked() {
                                        add = Some(e.path.clone());
                                        ui.close_menu();
                                    }
                                    for (c, label) in [('v', "View (colours / hex)"), ('c', "Copy path"), ('t', "Copy to Termux home"), ('d', "Delete")] {
                                        if ui.button(label).clicked() {
                                            act = Some((c, e.path.clone()));
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }
                        });
                    }
                });
            }
        }
        if let Some(pb) = add {
            self.add_file(pb);
        }
        if let Some((c, pb)) = act {
            self.x.fl_cache = None;
            self.file_action(&ctx, c, &pb);
        }
        if let Some((pb, is_dir)) = go {
            if is_dir {
                self.path_edit = pb.display().to_string();
                self.dir = pb;
            } else {
                self.open_file(pb);
            }
        }
    }

    // ---------------- Outputs ----------------
    pub(super) fn page_outputs(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let ctx = ui.ctx().clone();
        let mut attach = None;
        let mut del = None;
        let mut set_a: Option<PathBuf> = None;
        let mut set_b: Option<PathBuf> = None;
        let mut share_p: Option<PathBuf> = None;
        let mut termux_p: Option<PathBuf> = None;
        let mut html_p: Option<PathBuf> = None;
        let mut job: Option<Vec<String>> = None;
        ui.horizontal_wrapped(|ui| {
            if ui.add(egui::Button::new("Zip all outputs").fill(p.accent)).clicked() {
                job = Some(vec!["bundle".into()]);
            }
            if ui.button("Copy to Download").clicked() {
                job = Some(vec!["bundle".into(), "--copy".into()]);
            }
            if ui.button("Zip + AI sandbox").clicked() {
                job = Some(vec!["bundle".into(), "--sandbox".into()]);
            }
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (title, dir) in [("Output folder (saved results)", config::export_dir()), ("AI sandbox (files the AI wrote)", config::sandbox_dir())] {
                ui.label(RichText::new(title).strong().color(p.gold));
                ui.label(RichText::new(dir.display().to_string()).small().color(p.dim));
                match tools::list_dir(&dir) {
                    Err(e) => {
                        ui.colored_label(p.red, e);
                    }
                    Ok(list) => {
                        let files: Vec<_> = list.into_iter().filter(|e| !e.is_dir && !e.name.starts_with("session_")).collect();
                        if files.is_empty() {
                            ui.label(RichText::new("empty").color(p.dim));
                        }
                        for e in files {
                            egui::Frame::none().fill(p.card).stroke(ol(p)).rounding(8.0).inner_margin(8.0).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let size = std::fs::metadata(&e.path).map(|m| size_label(m.len())).unwrap_or_default();
                                ui.label(RichText::new(&e.name).strong());
                                ui.label(RichText::new(format!("{} · {}", e.badge, size)).small().color(p.dim));
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Attach").clicked() {
                                        attach = Some(e.path.clone());
                                    }
                                    ui.menu_button("⋯", |ui| {
                                        if ui.button("Share text").clicked() {
                                            share_p = Some(e.path.clone());
                                        }
                                        if ui.button("To Termux").clicked() {
                                            termux_p = Some(e.path.clone());
                                        }
                                        if matches!(e.path.extension().and_then(|x| x.to_str()), Some("md" | "txt")) && ui.button("Export HTML").clicked() {
                                            html_p = Some(e.path.clone());
                                        }
                                        if ui.button("Compare A").clicked() {
                                            set_a = Some(e.path.clone());
                                        }
                                        if ui.button("Compare B").clicked() {
                                            set_b = Some(e.path.clone());
                                        }
                                        if ui.button("Copy path").clicked() {
                                            super::copy(&ctx, e.path.display().to_string());
                                        }
                                    });
                                    if ui.button("Delete").clicked() {
                                        del = Some(e.path.clone());
                                    }
                                });
                            });
                        }
                    }
                }
                ui.add_space(10.0);
            }
        });
        if let Some(a) = job {
            self.page = Page::Chat;
            self.run_local_pub(ui.ctx(), a);
        }
        if let Some(pb) = html_p {
            self.page = Page::Chat;
            self.push(Kind::Info, "Exporting HTML. Open the .html in a browser and use Print > Save as PDF for a PDF.");
            self.run_local_pub(ui.ctx(), vec!["html".into(), pb.display().to_string()]);
        }
        if let Some(pb) = share_p {
            match std::fs::read(&pb) {
                Ok(b) if crate::util::printable_ratio(&b[..b.len().min(4096)]) > 0.85 => {
                    let t = String::from_utf8_lossy(&b).into_owned();
                    self.share(&t);
                }
                Ok(_) => self.push(Kind::Error, "! only text files can be shared as text; use Copy to Download and share the file from your file manager"),
                Err(e) => self.push(Kind::Error, &format!("! {e}")),
            }
        }
        if let Some(pb) = termux_p {
            let dir = config::export_dir();
            let name = pb.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let cmd = format!("cd ~/storage/downloads/{} && ls -l {}", dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), name);
            match std::fs::read(&pb) {
                Ok(b) if b.len() < 80_000 && crate::util::printable_ratio(&b[..b.len().min(4096)]) > 0.85 => {
                    let t = String::from_utf8_lossy(&b).into_owned();
                    if crate::android_perm::send_to_package("com.termux", &t) {
                        self.push(Kind::Info, "Sent to Termux (it asks where to save the text).");
                    } else {
                        self.push(Kind::Error, "! Termux is not installed (or blocked sharing). Install Termux, then try again.");
                    }
                }
                _ => {
                    super::copy(&ctx, cmd.clone());
                    self.push(Kind::Info, &format!("This file is binary or large. Copied a Termux command. In Termux run `termux-setup-storage` once, then paste:\n{cmd}"));
                    crate::android_perm::open_package("com.termux");
                }
            }
        }
        if let Some(pb) = set_a {
            self.cmp_a = pb.display().to_string();
            self.page = Page::Compare;
        }
        if let Some(pb) = set_b {
            self.cmp_b = pb.display().to_string();
            self.page = Page::Compare;
        }
        if let Some(pb) = attach {
            self.open_file(pb);
        }
        if let Some(pb) = del {
            let _ = std::fs::remove_file(pb);
        }
    }

    // ---------------- Compare ----------------
    pub(crate) fn compare(&mut self) {
        let read = |p: &str| -> Result<String, String> {
            let b = std::fs::read(p.trim()).map_err(|e| format!("{p}: {e}"))?;
            if b.len() > 6 << 20 {
                return Err(format!("{p}: file is larger than 6 MB"));
            }
            Ok(String::from_utf8_lossy(&b).into_owned())
        };
        match (read(&self.cmp_a), read(&self.cmp_b)) {
            (Ok(a), Ok(b)) => {
                let ops = diff::diff_lines(&a, &b);
                let (add, del) = diff::counts(&ops);
                self.cmp_msg = if add + del == 0 { "Files are identical.".into() } else { format!("+{add} added · -{del} removed") };
                let mut rows = diff::hunks(&ops, 3);
                rows.truncate(4000);
                self.cmp_rows = rows;
            }
            (Err(e), _) | (_, Err(e)) => {
                self.cmp_msg = format!("! {e}");
                self.cmp_rows.clear();
            }
        }
    }

    pub(super) fn page_compare(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        ui.label(RichText::new("Compare two files line by line, for example the original script and its .deobf.lua.").small().color(p.dim));
        ui.label("A (original)");
        field(ui, &mut self.cmp_a, "path to file A", false, 1, true);
        ui.label("B (result)");
        field(ui, &mut self.cmp_b, "path to file B", false, 1, true);
        ui.horizontal_wrapped(|ui| {
            if ui.button("A = attached file").clicked() {
                if let Some(f) = &self.file {
                    self.cmp_a = f.display().to_string();
                }
            }
            if ui.button("B = last output").clicked() {
                if let Some(l) = &self.last_written {
                    self.cmp_b = l.display().to_string();
                }
            }
            if ui.button("Swap").clicked() {
                std::mem::swap(&mut self.cmp_a, &mut self.cmp_b);
            }
            if ui.add(egui::Button::new("Compare").fill(p.accent)).clicked() {
                self.compare();
            }
        });
        if !self.cmp_msg.is_empty() {
            ui.label(RichText::new(&self.cmp_msg).strong().color(if self.cmp_msg.starts_with('!') { p.red } else { p.gold }));
        }
        ui.separator();
        egui::ScrollArea::both().auto_shrink([false, false]).id_salt("diff").show(ui, |ui| {
            for (op, text) in &self.cmp_rows {
                let (prefix, col, bg) = match op {
                    Some(diff::Op::Add) => ("+ ", p.green, Color32::from_rgba_unmultiplied(61, 220, 132, 22)),
                    Some(diff::Op::Del) => ("- ", p.red, Color32::from_rgba_unmultiplied(240, 71, 71, 22)),
                    Some(diff::Op::Same) => ("  ", p.dim, Color32::TRANSPARENT),
                    None => ("", p.gold, Color32::TRANSPARENT),
                };
                let shown: String = text.chars().take(400).collect();
                ui.add(egui::Label::new(RichText::new(format!("{prefix}{shown}")).monospace().size(12.0).color(col).background_color(bg)).extend());
            }
        });
    }

    // ---------------- Usage ----------------
    pub(super) fn page_usage(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let today = usage::today();
        let d = self.usage.day(&today);
        let month = self.usage.sum(&today[..7]);
        let all = self.usage.sum("");
        let price = self.cfg.price_per_m as f64;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new("Token counts are estimates (about 4 characters per token). Your provider's dashboard has the exact numbers.").small().color(p.dim));
            ui.add_space(6.0);
            for (title, u) in [("Today", d.clone()), ("This month", month.clone()), ("All time", all)] {
                egui::Frame::none().fill(p.card).stroke(ol(p)).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(title).strong().color(p.gold));
                    ui.label(format!("{} tokens  ({} in · {} out)", usage::human(u.tokens()), usage::human(u.tok_in), usage::human(u.tok_out)));
                    ui.label(format!("{} requests · {}m {}s working", u.reqs, u.secs / 60, u.secs % 60));
                    if price > 0.0 {
                        ui.label(RichText::new(format!("≈ ${:.4} at ${price}/1M tokens", u.tokens() as f64 / 1e6 * price)).color(p.dim));
                    }
                });
                ui.add_space(6.0);
            }
            ui.label(format!("This chat: {} tokens", usage::human(self.usage.chat_tokens(&self.chat_id))));

            ui.add_space(8.0);
            ui.separator();
            ui.label(RichText::new("Limits (0 = no limit)").strong().size(17.0).color(p.accent));
            ui.label(RichText::new("Warns at 80% and stops the AI at 100%.").small().color(p.dim));
            ui.horizontal(|ui| {
                ui.label("Daily tokens");
                ui.add(egui::DragValue::new(&mut self.cfg.lim_day_tokens).speed(1000.0).range(0..=2_000_000_000u64));
            });
            ui.horizontal(|ui| {
                ui.label("Daily requests");
                ui.add(egui::DragValue::new(&mut self.cfg.lim_day_reqs).speed(1.0).range(0..=100_000u32));
            });
            ui.horizontal(|ui| {
                ui.label("Monthly tokens");
                ui.add(egui::DragValue::new(&mut self.cfg.lim_month_tokens).speed(5000.0).range(0..=2_000_000_000u64));
            });
            ui.horizontal(|ui| {
                ui.label("Per-chat tokens");
                ui.add(egui::DragValue::new(&mut self.cfg.lim_chat_tokens).speed(1000.0).range(0..=2_000_000_000u64));
            });
            ui.horizontal(|ui| {
                ui.label("Price per 1M tokens ($)");
                ui.add(egui::DragValue::new(&mut self.cfg.price_per_m).speed(0.05).range(0.0..=1000.0));
            });
            for (label, used, lim) in self.limits() {
                let f = (used as f32 / lim as f32).min(1.0);
                ui.add(egui::ProgressBar::new(f).fill(if f >= 1.0 { p.red } else if f >= 0.8 { p.gold } else { p.green }).text(format!("{label}: {} / {}", usage::human(used), usage::human(lim))));
            }
            ui.horizontal_wrapped(|ui| {
                if self.override_day == today {
                    ui.label(RichText::new("Limits are allowed for today.").color(p.gold));
                } else if ui.button("Allow anyway for today").clicked() {
                    self.override_day = today.clone();
                }
                if ui.button("Reset today").clicked() {
                    self.usage.days.remove(&today);
                    self.usage.save();
                }
                if ui.button("Clear all usage").clicked() {
                    self.usage = usage::Usage::default();
                    self.usage.save();
                }
            });

            ui.add_space(8.0);
            ui.separator();
            ui.label(RichText::new("Last 14 days").strong().size(17.0).color(p.accent));
            let rows: Vec<(String, u64)> = self.usage.days.iter().rev().take(14).map(|(k, v)| (k.clone(), v.tokens())).collect();
            let max = rows.iter().map(|r| r.1).max().unwrap_or(1).max(1);
            if rows.is_empty() {
                ui.label(RichText::new("No usage recorded yet.").color(p.dim));
            }
            for (k, t) in rows {
                ui.add(egui::ProgressBar::new(t as f32 / max as f32).fill(p.accent).text(format!("{k}   {}", usage::human(t))));
            }
            ui.add_space(20.0);
        });
    }

    // ---------------- Prompts ----------------
    pub(super) fn page_prompts(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let mut use_idx = None;
        let mut del_idx = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new("Tap a prompt to put it in the chat box.").color(p.dim));
            for (i, (t, b)) in self.cfg.prompts.iter().enumerate() {
                egui::Frame::none().fill(p.card).stroke(ol(p)).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(t).strong().color(p.accent));
                    ui.add(egui::Label::new(RichText::new(crate::util::short(b, 160)).small().color(p.dim)).wrap());
                    ui.horizontal(|ui| {
                        if ui.button("Use").clicked() {
                            use_idx = Some(i);
                        }
                        if ui.button("Delete").clicked() {
                            del_idx = Some(i);
                        }
                    });
                });
            }
            ui.add_space(10.0);
            ui.label(RichText::new("New prompt").strong().color(p.gold));
            field(ui, &mut self.p_title, "title", false, 1, true);
            field(ui, &mut self.p_body, "what should the AI do?", false, 3, false);
            if ui.add(egui::Button::new("Save prompt").fill(p.accent)).clicked() && !self.p_title.trim().is_empty() && !self.p_body.trim().is_empty() {
                self.cfg.prompts.push((self.p_title.trim().to_string(), self.p_body.trim().to_string()));
                self.p_title.clear();
                self.p_body.clear();
            }
        });
        if let Some(i) = use_idx {
            self.input = self.cfg.prompts[i].1.clone();
            self.page = Page::Chat;
        }
        if let Some(i) = del_idx {
            self.cfg.prompts.remove(i);
        }
    }

    // ---------------- Tools ----------------
    pub(super) fn page_tools(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new("Attached file tools").strong().size(16.0).color(p.accent));
            ui.label(RichText::new(match &self.file { Some(f) => format!("File: {}", f.display()), None => "Attach a file first (Files page).".to_string() }).size(12.0).color(p.dim));
            let groups: [(&str, &[(&str, &str)]); 4] = [
                ("Lua", &[("Beautify", "beautify"), ("Minify", "minify"), ("Clean up", "clean"), ("Hidden strings", "lstrings")]),
                ("APK / DEX", &[("Manifest", "manifest"), ("DEX classes", "dex")]),
                ("Binary / text", &[("Hex view", "hex"), ("Strings", "strings"), ("Secrets", "secrets")]),
                ("Reports", &[("Full report", "full"), ("Search", "")]),
            ];
            for (gi, (gname, items)) in groups.iter().enumerate() {
                egui::CollapsingHeader::new(RichText::new(*gname).strong().color(p.gold)).default_open(gi == 0).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (label, args) in items.iter() {
                            if ui.button(*label).clicked() {
                                if args.is_empty() {
                                    self.input = "/search ".into();
                                    self.page = Page::Chat;
                                } else if let Some(f) = self.need_file() {
                                    self.run_local(&ctx, vec![args.to_string(), f]);
                                    self.page = Page::Chat;
                                }
                            }
                        }
                    });
                });
            }
            ui.separator();
            ui.label(RichText::new("Quick decoders - instant, offline, no AI.").color(p.dim));
            egui::ComboBox::from_label("Operation").selected_text(calc::OPS[self.t_op].1).show_ui(ui, |ui| {
                for (i, (_, name)) in calc::OPS.iter().enumerate() {
                    ui.selectable_value(&mut self.t_op, i, *name);
                }
            });
            field(ui, &mut self.t_in, "input text (paste here)", false, 5, false);
            let op = calc::OPS[self.t_op].0;
            if matches!(op, "xor" | "rc4") {
                field(ui, &mut self.t_key, "key (text, or 0xHEX)", false, 1, true);
            }
            ui.checkbox(&mut self.t_hex, "Input is hex bytes");
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new("Run").fill(p.accent)).clicked() {
                    self.t_out = calc::run(op, &self.t_in, &self.t_key, self.t_hex);
                }
                if ui.button("Clear").clicked() {
                    self.t_in.clear();
                    self.t_out.clear();
                }
                if ui.button("Swap").clicked() {
                    std::mem::swap(&mut self.t_in, &mut self.t_out);
                }
            });
            if !self.t_out.is_empty() {
                ui.separator();
                ui.label(RichText::new("Result").strong().color(p.gold));
                egui::Frame::none().fill(p.card).stroke(ol(p)).rounding(8.0).inner_margin(8.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(&self.t_out).monospace().size(13.0)).wrap());
                });
                ui.horizontal(|ui| {
                    if ui.button("Copy").clicked() {
                        super::copy(&ctx, self.t_out.clone());
                    }
                    if ui.button("Send to chat").clicked() {
                        self.input = format!("Analyse this decoded data:\n{}", crate::util::short(&self.t_out, 1500));
                        self.page = Page::Chat;
                    }
                });
            }
        });
    }

    // ---------------- Select & copy sheet ----------------
    /// Bottom sheet with real text selection: drag, double-tap = word, triple-tap = line.
    pub(super) fn select_sheet(&mut self, ctx: &egui::Context) {
        let Some(text) = self.sel_text.clone() else { return };
        let p = self.pal;
        let id = egui::Id::new("kx_sel_edit");
        let n = text.chars().count();
        let selected = |ctx: &egui::Context| -> String {
            egui::TextEdit::load_state(ctx, id)
                .and_then(|s| s.cursor.char_range())
                .map(|r| {
                    let (a, b) = (r.primary.index.min(r.secondary.index), r.primary.index.max(r.secondary.index));
                    text.chars().skip(a).take(b - a).collect::<String>()
                })
                .unwrap_or_default()
        };
        let mut open = true;
        let (sw, sh) = ((ctx.screen_rect().width() - 16.0).max(240.0), (ctx.screen_rect().height() * 0.6).max(260.0));
        let fs = self.cfg.font_size;
        egui::Window::new("Select & copy")
            .open(&mut open)
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -(self.inset.1 + 6.0)])
            .fixed_size([sw, sh])
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(RichText::new("Drag to select. Double-tap a word, triple-tap a line.").size(12.0).color(p.dim));
                ui.horizontal(|ui| {
                    if ui.button("COPY").clicked() {
                        let s = selected(ctx);
                        let all = s.is_empty();
                        super::copy(ctx, if all { text.clone() } else { s });
                        self.push(Kind::Info, if all { "Copied everything." } else { "Copied selection." });
                    }
                    if ui.button("ALL").clicked() {
                        if let Some(mut st) = egui::TextEdit::load_state(ctx, id) {
                            let r = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n));
                            st.cursor.set_char_range(Some(r));
                            st.store(ctx, id);
                        }
                    }
                    if ui.button("SHARE").clicked() {
                        let s = selected(ctx);
                        crate::android_perm::share_text("Kryptx", if s.is_empty() { &text } else { &s });
                    }
                });
                egui::ScrollArea::vertical().max_height(sh - 96.0).show(ui, |ui| {
                    let mut view: &str = text.as_str();
                    ui.add(egui::TextEdit::multiline(&mut view).id(id).font(egui::FontId::monospace(fs)).desired_width(f32::INFINITY).desired_rows(8));
                });
            });
        if !open {
            self.sel_text = None;
        }
    }

    // ---------------- App lock ----------------
    pub(super) fn lock_screen(&mut self, ctx: &egui::Context) {
        let p = self.pal;
        let top = self.inset.0;
        let mut key: Option<&'static str> = None;
        let wait = self.pin_until.and_then(|t| t.checked_duration_since(std::time::Instant::now()));
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(top + 24.0);
            ui.vertical_centered(|ui| {
                super::logo(ui, 64.0, p);
                ui.label(RichText::new("Kryptx").size(28.0).strong().color(p.accent));
                ui.label(RichText::new("Enter your PIN").color(p.dim));
                ui.add_space(10.0);
                {
                    // dots are painted (the font has no ● glyph)
                    let n = self.pin_entry.len().max(1);
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(n as f32 * 22.0, 26.0), egui::Sense::hover());
                    for i in 0..n {
                        let c = egui::pos2(rect.left() + 11.0 + i as f32 * 22.0, rect.center().y);
                        if self.pin_entry.is_empty() {
                            ui.painter().circle_stroke(c, 5.0, egui::Stroke::new(1.0_f32, p.dim));
                        } else {
                            ui.painter().circle_filled(c, 6.0, p.cream);
                        }
                    }
                }
                if let Some(w) = wait {
                    ui.label(RichText::new(format!("Too many attempts. Try again in {} s", w.as_secs() + 1)).color(p.red));
                    ctx.request_repaint_after(std::time::Duration::from_millis(500));
                } else if !self.pin_err.is_empty() {
                    ui.label(RichText::new(&self.pin_err).color(p.red));
                } else {
                    ui.label(" ");
                }
                if self.pin_fail > 0 && wait.is_none() {
                    ui.label(RichText::new(format!("{} wrong attempt(s)", self.pin_fail)).small().color(p.dim));
                }
                ui.add_space(10.0);
                for row in [["1", "2", "3"], ["4", "5", "6"], ["7", "8", "9"], ["DEL", "0", "OK"]] {
                    ui.horizontal(|ui| {
                        let total = 3.0 * 78.0 + 2.0 * ui.spacing().item_spacing.x;
                        ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                        for k in row {
                            let (txt, fill) = match k {
                                "OK" => (RichText::new(k).size(20.0).strong().color(Color32::BLACK), p.accent),
                                "DEL" => (RichText::new(k).size(16.0).strong().color(p.dim), p.panel),
                                _ => (RichText::new(k).size(24.0).strong(), p.card),
                            };
                            let b = egui::Button::new(txt).fill(fill).stroke(ol(p)).rounding(29.0).min_size(egui::vec2(78.0, 58.0));
                            if ui.add_enabled(wait.is_none(), b).clicked() {
                                key = Some(k);
                            }
                        }
                    });
                }
                ui.add_space(14.0);
                egui::CollapsingHeader::new(RichText::new("Forgot PIN?").small().color(p.dim)).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new("The PIN is stored only as a hash on this phone and cannot be recovered. To reset it, clear Kryptx data in Android Settings > Apps > Kryptx > Storage (your chats and settings are removed).").small().color(p.dim)).wrap());
                });
            });
        });
        if key.is_none() && wait.is_none() {
            // hardware / on-screen keyboard digits
            ctx.input(|i| {
                for e in &i.events {
                    match e {
                        egui::Event::Text(t) => {
                            if let Some(c) = t.chars().next().filter(|c| c.is_ascii_digit()) {
                                key = Some(["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"][c as usize - '0' as usize]);
                            }
                        }
                        egui::Event::Key { key: egui::Key::Backspace, pressed: true, .. } => key = Some("DEL"),
                        egui::Event::Key { key: egui::Key::Enter, pressed: true, .. } => key = Some("OK"),
                        _ => {}
                    }
                }
            });
        }
        let Some(k) = key else { return };
        let mut check = false;
        match k {
            "DEL" => {
                self.pin_entry.pop();
                self.pin_err.clear();
            }
            "OK" => check = true,
            d => {
                if self.pin_entry.len() < 8 {
                    self.pin_entry.push_str(d);
                    self.pin_err.clear();
                }
                if crate::pin::verify(&self.pin_entry, &self.cfg.pin_hash) {
                    self.unlock();
                    return;
                }
                check = self.pin_entry.len() >= 8;
            }
        }
        if check {
            if crate::pin::verify(&self.pin_entry, &self.cfg.pin_hash) {
                self.unlock();
            } else {
                self.pin_fail += 1;
                self.pin_err = "Wrong PIN".into();
                self.pin_entry.clear();
                let s = crate::pin::lockout_secs(self.pin_fail);
                if s > 0 {
                    self.pin_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(s));
                }
            }
        }
    }

    fn unlock(&mut self) {
        self.locked = false;
        self.pin_entry.clear();
        self.pin_err.clear();
        self.pin_fail = 0;
        self.pin_until = None;
    }

    // ---------------- Settings ----------------
    pub(super) fn page_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new("Changes save automatically.").small().color(p.dim));

            // --- AI ---
            ui.add_space(6.0);
            egui::CollapsingHeader::new(RichText::new("AI").strong().size(17.0).color(p.accent)).default_open(true).show(ui, |ui| {
            let before = self.cfg.provider.clone();
            egui::ComboBox::from_label("Provider").selected_text(self.cfg.provider.clone()).show_ui(ui, |ui| {
                for pr in ["nvidia", "groq", "openrouter", "openai", "apinex", "ollama", "lmstudio", "llamacpp", "custom"] {
                    ui.selectable_value(&mut self.cfg.provider, pr.to_string(), pr);
                }
            });
            if self.cfg.provider != before {
                let (e, m) = config::preset(&self.cfg.provider);
                self.cfg.endpoint = e.into();
                self.cfg.model = m.into();
                self.models.clear();
                self.model_msg.clear();
            }
            if ui.checkbox(&mut self.cfg.offline, "Offline mode (no AI calls: messages run the built-in full pipeline on the attached file)").changed() {
                self.persist();
            }
            ui.label(RichText::new("For a local model: install Ollama or llama.cpp in Termux, start the server, then pick ollama / llamacpp above. No key and no internet needed.").small().color(p.dim));
            ui.label("Endpoint");
            field(ui, &mut self.cfg.endpoint, "https://…", false, 1, true);
            ui.label("API key");
            field(ui, &mut self.cfg.api_key, "paste API key", false, 1, true);
            ui.label(RichText::new(if self.cfg.api_key.is_empty() { "No key saved".to_string() } else { format!("Key saved in app storage ({} chars)", self.cfg.api_key.len()) }).small().color(p.dim));
            ui.label("Model");
            field(ui, &mut self.cfg.model, "model id", false, 1, true);
            ui.horizontal(|ui| {
                if ui.button("Test connection / load models").clicked() {
                    self.fetch_models(ctx);
                }
                ui.label(RichText::new(&self.model_msg).small().color(p.dim));
            });
            if !self.models.is_empty() {
                ui.add(egui::TextEdit::singleline(&mut self.model_filter).hint_text("filter models").desired_width(f32::INFINITY));
                let q = self.model_filter.to_lowercase();
                egui::ScrollArea::vertical().id_salt("models").max_height(180.0).show(ui, |ui| {
                    for m in self.models.clone().into_iter().filter(|m| q.is_empty() || m.to_lowercase().contains(&q)).take(300) {
                        if ui.selectable_label(self.cfg.model == m, &m).clicked() {
                            self.cfg.model = m;
                        }
                    }
                });
            }
            ui.checkbox(&mut self.cfg.sandbox_copy, "Copy attached files into the app sandbox (works even without storage access)");
            ui.add_space(6.0);
            ui.label(RichText::new("Behaviour").strong().color(p.gold));
            ui.checkbox(&mut self.cfg.thinking, "Thinking - AI shows its reasoning and explains each step");
            ui.checkbox(&mut self.cfg.yolo, "YOLO - AI may run shell commands in Termux, download, install and run scripts without asking");
            if self.cfg.yolo {
                ui.label(RichText::new("YOLO is on. The AI works inside the Kryptx_out/work folder, but Termux shell commands are not a hard security boundary (a few dangerous commands are blocked). Turn it off to disable the shell and installs.").small().color(p.gold));
            }
            ui.checkbox(&mut self.cfg.auto_export, "Save files the AI creates (decrypted scripts, reports) to the output folder when a run ends");
            ui.add(egui::Slider::new(&mut self.cfg.timeout_secs, 20..=300).text("wait time (s)"));
            ui.add(egui::Slider::new(&mut self.cfg.max_tokens, 256..=8192).text("max reply tokens"));
            ui.add(egui::Slider::new(&mut self.cfg.retries, 0..=5).text("auto-retries"));
            ui.label("Fallback model (used if the main model keeps failing)");
            field(ui, &mut self.cfg.fallback_model, "optional, e.g. meta/llama-3.3-70b-instruct", false, 1, true);
            ui.checkbox(&mut self.cfg.allow_install, "Allow package installs (already included when YOLO is on)");
            });

            // --- App lock, notifications, backup ---
            ui.add_space(6.0);
            egui::CollapsingHeader::new(RichText::new("Termux (needed for the AI)").strong().size(17.0).color(p.accent)).default_open(!crate::termux::ready()).show(ui, |ui| {
                self.termux_section(ui, ctx);
            });
            egui::CollapsingHeader::new(RichText::new("Models & keys").strong().size(17.0).color(p.accent)).default_open(false).show(ui, |ui| {
                self.models_section(ui);
            });
            egui::CollapsingHeader::new(RichText::new("Privacy & safety").strong().size(17.0).color(p.accent)).default_open(false).show(ui, |ui| {
            ui.label(RichText::new("App integrity").strong().color(p.gold));
            ui.label(RichText::new("Shows the signing key and APK hash so you can check that this install matches the GitHub release. The app also warns if its signing key ever changes.").size(12.0).color(p.dim));
            if ui.button("Verify this app").clicked() {
                self.verify_app(ctx);
            }
            let rep = self.integ_report.lock().map(|g| g.clone()).unwrap_or_default();
            if !rep.is_empty() {
                ui.label(RichText::new(&rep).monospace().size(11.0));
                if ui.button("Copy report").clicked() {
                    super::copy(ctx, &rep);
                }
            }
            if ui.checkbox(&mut self.cfg.secure_window, "Block screenshots and hide in recent apps (best effort)").changed() {
                let ok = crate::android_perm::set_secure(self.cfg.secure_window);
                self.bk_msg = if ok { "Screen protection updated (fully applies after restarting the app)".into() } else { "Android refused this right now; it is applied at next start".into() };
            }
            if ui.button("View AI action log").clicked() {
                self.show_audit();
            }
            if ui.button("Safe mode: AI shell off, installs off").clicked() {
                self.cfg.yolo = false;
                self.cfg.allow_install = false;
                self.bk_msg = "Safe mode on: the AI cannot run shell commands or install packages".into();
            }
            if self.cfg.pin_hash.is_empty() {
                ui.label(RichText::new("App lock (PIN): asks for a PIN when you open the app or come back after 45 s away.").size(12.0).color(p.dim));
                ui.add(egui::TextEdit::singleline(&mut self.pin_a).password(true).hint_text("new PIN (4-8 digits)"));
                ui.add(egui::TextEdit::singleline(&mut self.pin_b).password(true).hint_text("repeat PIN"));
                if ui.button("Turn on app lock").clicked() {
                    if !crate::pin::valid(&self.pin_a) {
                        self.pin_msg = "! PIN must be 4-8 digits".into();
                    } else if self.pin_a != self.pin_b {
                        self.pin_msg = "! PINs do not match".into();
                    } else {
                        self.cfg.pin_hash = crate::pin::make(&self.pin_a);
                        self.pin_msg = "App lock is on".into();
                        self.pin_a.clear();
                        self.pin_b.clear();
                    }
                }
            } else {
                ui.label(RichText::new("App lock is ON.").color(p.green));
                ui.add(egui::TextEdit::singleline(&mut self.pin_a).password(true).hint_text("current PIN"));
                if ui.button("Turn off app lock").clicked() {
                    if crate::pin::verify(&self.pin_a, &self.cfg.pin_hash) {
                        self.cfg.pin_hash.clear();
                        self.locked = false;
                        self.pin_msg = "App lock is off".into();
                    } else {
                        self.pin_msg = "! wrong PIN".into();
                    }
                    self.pin_a.clear();
                }
            }
            if !self.pin_msg.is_empty() {
                ui.label(RichText::new(&self.pin_msg).small().color(p.gold));
            }
            ui.add_space(4.0);
            if ui.checkbox(&mut self.cfg.notify, "Notify me when the AI finishes while the app is in the background").changed() && self.cfg.notify {
                crate::android_perm::request_notification_permission();
            }
            if ui.small_button("Test clipboard (copy / paste)").clicked() {
                self.pin_msg = crate::android_perm::clipboard_diag();
            }
            if ui.small_button("Send a test notification").clicked() {
                crate::android_perm::request_notification_permission();
                if !crate::android_perm::notify("Kryptx", "Notifications work.") {
                    self.pin_msg = "! Android refused the notification (allow notifications for Kryptx in system settings)".into();
                }
            }
            ui.add_space(4.0);
            ui.label(RichText::new("Backup & restore (chats, usage, settings) - saved in Download/kryptx_out").size(12.0).color(p.dim));
            ui.checkbox(&mut self.bk_secrets, "Include API key and PIN (keep that zip private)");
            ui.horizontal(|ui| {
                if ui.button("Create backup").clicked() {
                    self.bk_msg = match crate::backup::create(self.bk_secrets) {
                        Ok(p) => format!("saved {}", p.display()),
                        Err(e) => format!("! {e}"),
                    };
                }
                if ui.button("Restore latest").clicked() {
                    self.bk_msg = match crate::backup::latest() {
                        Some(zp) => match crate::backup::restore(&zp) {
                            Ok(m) => {
                                self.cfg = config::Config::load();
                                m
                            }
                            Err(e) => format!("! {e}"),
                        },
                        None => "! no kryptx_backup_*.zip found in Download/kryptx_out".into(),
                    };
                }
            });
            if !self.bk_msg.is_empty() {
                ui.label(RichText::new(&self.bk_msg).small().color(p.gold));
            }
            });

            // --- Appearance ---
            ui.add_space(10.0);
            ui.separator();
            egui::CollapsingHeader::new(RichText::new("Text size & theme").strong().size(17.0).color(p.accent)).default_open(false).show(ui, |ui| {
            ui.add(egui::Slider::new(&mut self.cfg.font_size, 11.0..=22.0).text("chat text size"));
            let z = self.cfg.zoom;
            ui.add(egui::Slider::new(&mut self.cfg.zoom, 0.7..=1.8).text("interface zoom"));
            if (self.cfg.zoom - z).abs() > f32::EPSILON && !ui.input(|i| i.pointer.any_down()) {
                ctx.set_zoom_factor(self.cfg.zoom);
            }
            if ui.input(|i| i.pointer.any_released()) {
                ctx.set_zoom_factor(self.cfg.zoom);
            }
            field(ui, &mut self.cfg.user_name, "your name (shown in the greeting)", false, 1, true);
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.cfg.theme, "redline".to_string(), "Black & Red");
                ui.selectable_value(&mut self.cfg.theme, "oled".to_string(), "OLED black");
                ui.selectable_value(&mut self.cfg.theme, "graphite".to_string(), "Graphite");
                ui.selectable_value(&mut self.cfg.theme, "light".to_string(), "Light");
                ui.selectable_value(&mut self.cfg.theme, "claude".to_string(), "Warm light");
                ui.selectable_value(&mut self.cfg.theme, "claude-dark".to_string(), "Warm dark");
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Accent");
                ui.selectable_value(&mut self.cfg.accent, "auto".to_string(), "Auto");
                for (id, name, rgb) in super::ACCENTS {
                    let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                    ui.selectable_value(&mut self.cfg.accent, id.to_string(), RichText::new(*name).color(col));
                }
            });
            if ui.checkbox(&mut self.cfg.battery_saver, "Battery saver (slower refresh, fewer wake-ups)").changed() {
                self.persist();
            }
            ui.checkbox(&mut self.cfg.compact, "Compact mode (tighter spacing, fits more on screen)");
            ui.checkbox(&mut self.cfg.auto_fit, "Auto-fit screen (status bar, navigation bar, keyboard)");
            if self.cfg.auto_fit {
                ui.label(RichText::new("Detected automatically (notch and punch-hole included). Nudge if your device is off:").size(12.0).color(p.dim));
                ui.add(egui::Slider::new(&mut self.cfg.adj_top, -30.0..=80.0).text("top adjust"));
                ui.add(egui::Slider::new(&mut self.cfg.adj_bottom, -30.0..=80.0).text("bottom adjust"));
                if ui.button("Reset adjust").clicked() {
                    self.cfg.adj_top = 0.0;
                    self.cfg.adj_bottom = 0.0;
                }
            }
            if !self.cfg.auto_fit {
                ui.add(egui::Slider::new(&mut self.cfg.safe_top, 0.0..=80.0).text("top space"));
                ui.add(egui::Slider::new(&mut self.cfg.safe_bottom, 0.0..=80.0).text("bottom space"));
                ui.add(egui::Slider::new(&mut self.cfg.kb_lift, 0.0..=400.0).text("keyboard lift"));
            }
            });

            // --- Auto-try ---
            ui.add_space(10.0);
            ui.separator();
            egui::CollapsingHeader::new(RichText::new("Auto-try").strong().size(17.0).color(p.accent)).default_open(false).show(ui, |ui| {
            ui.checkbox(&mut self.cfg.auto_try, "Try again automatically when a run fails or stops");
            ui.add(egui::Slider::new(&mut self.cfg.auto_tries, 0..=10).text("tries per request"));
            ui.add(egui::Slider::new(&mut self.cfg.auto_pause, 1..=60).text("first pause (s), doubles each try"));
            ui.add(egui::Slider::new(&mut self.cfg.max_steps, 6..=40).text("agent steps per run"));
            ui.add(egui::Slider::new(&mut self.cfg.auto_steps_times, 0..=6).text("auto-continue when steps run out (times)"));
            ui.checkbox(&mut self.cfg.auto_resume, "Resume automatically after the app was closed or slept during a run");
            ui.label(RichText::new("Covers network/API errors, empty or cut-off replies, the step limit and silent connection drops. Stop cancels a pending try.").small().color(p.dim));
            });

            // --- Permissions & storage ---
            ui.add_space(10.0);
            ui.separator();
            egui::CollapsingHeader::new(RichText::new("Permissions & storage").strong().size(17.0).color(p.accent)).default_open(false).show(ui, |ui| {
            self.all_files = crate::android_perm::has_all_files_access();
            ui.label(RichText::new(if self.all_files { "All files access: granted" } else { "All files access: NOT granted" }).color(if self.all_files { p.green } else { p.red }));
            if !self.all_files && ui.button("Grant all files access").clicked() {
                crate::android_perm::request_all_files_access();
            }
            ui.label(RichText::new("AI workspace (where scripts run and files are written)").strong().color(p.gold));
            for (val, label) in [("auto", "Auto: private sandbox, switch to Kryptx_out if denied"), ("private", "Private sandbox only"), ("out", "Kryptx_out/work only")] {
                if ui.radio(self.cfg.workspace == val, label).clicked() {
                    self.cfg.workspace = val.to_string();
                    self.persist();
                }
            }
            ui.label(RichText::new(format!("In use now: {}", config::workspace_dir(&self.cfg.workspace).display())).small().color(p.dim));
            if ui.button("Run access check").clicked() {
                let listing = if cfg!(target_os = "android") { Some(std::path::PathBuf::from("/sdcard/Download")) } else { None };
                self.x.access = crate::access::run_checks(&config::sandbox_dir(), &config::export_dir(), &config::work_dir(), self.all_files, listing.as_deref()).into_iter().map(|c| (c.name.to_string(), c.ok, c.detail)).collect();
            }
            for (name, ok, detail) in &self.x.access {
                ui.label(RichText::new(format!("{} {name}", if *ok { "OK  " } else { "FAIL" })).color(if *ok { p.green } else { p.red }));
                ui.label(RichText::new(detail).small().color(p.dim));
            }
            ui.add_space(6.0);
            ui.label(RichText::new(format!("Outputs: {}", config::export_dir().display())).small().color(p.dim));
            ui.label(RichText::new(format!("Sandbox: {}", config::sandbox_dir().display())).small().color(p.dim));
            ui.label(RichText::new(format!("Private data: {}", config::data_dir().display())).small().color(p.dim));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Clear sandbox").clicked() {
                    if let Ok(rd) = std::fs::read_dir(config::sandbox_dir()) {
                        for e in rd.flatten() {
                            let n = e.file_name().to_string_lossy().into_owned();
                            if !n.starts_with("session_") {
                                let _ = if e.path().is_dir() { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) };
                            }
                        }
                    }
                }
                if ui.button("Delete all saved chats").clicked() {
                    chats::delete_all();
                    self.chat_id.clear();
                    self.new_chat();
                }
            });
            });

            // --- Updates ---
            ui.add_space(10.0);
            ui.separator();
            egui::CollapsingHeader::new(RichText::new("Updates").strong().size(17.0).color(p.accent)).default_open(self.release.is_some()).show(ui, |ui| {
            ui.label(format!("Installed: v{VERSION}"));
            ui.checkbox(&mut self.cfg.auto_update, "Check for updates at start and every 6 h (notifies once per new version)");
            ui.checkbox(&mut self.cfg.auto_download, "Download updates automatically (uses mobile data if no Wi-Fi); you still tap Install");
            if ui.button("Fix everything").clicked() {
                self.fix_everything(ctx);
                self.page = Page::Chat;
            }
            ui.label("GitHub repository (owner/name)");
            field(ui, &mut self.cfg.repo, "owner/name", false, 1, true);
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.checking, egui::Button::new("Check now")).clicked() {
                    self.check_update(ctx, true);
                }
                if self.checking {
                    ui.label("checking…");
                }
            });
            if !self.update_msg.is_empty() {
                ui.label(RichText::new(&self.update_msg).color(if self.release.is_some() { p.green } else { p.dim }));
            }
            if let Some(r) = self.release.clone() {
                if !r.notes.trim().is_empty() {
                    ui.add(egui::Label::new(RichText::new(crate::util::short(&r.notes, 500)).small().color(p.dim)).wrap());
                }
                self.update_card(ui, &ctx);
            }
            });
            ui.add_space(20.0);
        });
    }

    // ---------------- Terms & Privacy ----------------
    pub(super) fn page_terms(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        ui.horizontal(|ui| {
            for (i, n) in ["Terms", "Privacy", "Security"].iter().enumerate() {
                ui.selectable_value(&mut self.legal_tab, i, *n);
            }
        });
        ui.separator();
        let text = match self.legal_tab {
            0 => legal::TERMS,
            1 => legal::PRIVACY,
            _ => legal::SECURITY,
        };
        if ui.small_button("Select & copy this page").clicked() {
            super::req_select(ui.ctx(), text);
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("legal").show(ui, |ui| md(ui, text, p.accent));
    }

    // ---------------- Help ----------------
    pub(super) fn page_help(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if ui.small_button("Select & copy the command list").clicked() {
                super::req_select(ui.ctx(), HELP);
            }
            ui.label(RichText::new("Getting started").strong().size(17.0).color(p.accent));
            for (i, s) in ["Open Settings and paste an API key (NVIDIA, Groq, OpenRouter or OpenAI), or choose a custom/local endpoint.", "Open Files, allow All-files access once, and tap an APK / Lua / DEX / .so file to attach it.", "In Chat, ask what you want: \"decrypt this\", \"what does this app do?\", \"find the key\".", "Use Stop to cancel a run. Chats are saved automatically under Saved chats. Tap a ● step to expand its result; use Find, Retry, Edit last and Export above the chat box."].iter().enumerate() {
                ui.add(egui::Label::new(format!("{}. {}", i + 1, s)).wrap());
            }
            ui.add_space(10.0);
            egui::CollapsingHeader::new("Slash commands").default_open(true).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(HELP).monospace().size(12.0)).wrap());
            });
            egui::CollapsingHeader::new("What can the AI do?").show(ui, |ui| {
                ui.add(egui::Label::new("It runs inside a sandbox: reads and writes files, runs the built-in Rust analysers (inspect, deobf, decrypt, strings, hex, ELF, APK), runs Python snippets, searches the web and fetches pages. Downloads and installs only happen when you allow installs in Settings.").wrap());
            });
            egui::CollapsingHeader::new("YOLO and Thinking modes").show(ui, |ui| {
                ui.add(egui::Label::new("Both are ON by default. Thinking shows the AI's reasoning and a one-line thought before each step. YOLO lets the AI download, install and run its own scripts without asking; it still cannot leave the app sandbox. Toggle with /yolo and /thinking or in Settings > AI > Behaviour.").wrap());
            });
            egui::CollapsingHeader::new("Auto-try and usage limits").show(ui, |ui| {
                ui.add(egui::Label::new("When the AI fails (network drop, rate limit, empty or cut-off reply, no response, step limit) Kryptx tries again with growing pauses and continues from where it stopped. Stop cancels it. Settings > Auto-try sets how many tries. The Usage page shows estimated tokens, requests and time, and can warn at 80% and stop at 100% of daily, monthly or per-chat limits.").wrap());
            });
            egui::CollapsingHeader::new("Copy and paste (Termux style)").show(ui, |ui| {
                ui.add(egui::Label::new("Select: tap Select, tap the first line, then the last line, then Copy. Or long-press a message and choose 'Select from here'. Copy last copies the latest answer; code blocks have their own Copy. Every text box has a Paste button and a long-press Paste/Copy/Clear menu. Prev / Next recall earlier commands, and the / - _ | ~ keys sit above the input.").wrap());
            });
            egui::CollapsingHeader::new("Slow or failing AI").show(ui, |ui| {
                ui.add(egui::Label::new("Replies stream live. On errors Kryptx retries automatically and can switch to a fallback model. Set the wait time, reply length, retries and fallback model in Settings > AI > Behaviour. Large models can be slow - try a smaller one.").wrap());
            });
            egui::CollapsingHeader::new("Hooked Lua runner (/run)").show(ui, |ui| {
                ui.add(egui::Label::new("Runs the attached Lua in a real, sandboxed Lua 5.4 (no files, no network, time and memory limits). Every loadstring layer it unpacks is saved, and the URLs / game APIs it calls are logged to a trace file. Best for MoonSec, IronBrew, Prometheus and Luraph loaders. Use /run 20 for a longer time limit.").wrap());
            });
            egui::CollapsingHeader::new("Compare (/diff)").show(ui, |ui| {
                ui.add(egui::Label::new("Shows what changed between two files, line by line. /diff compares the attached file with the last output. From Outputs, use Compare A / Compare B.").wrap());
            });
            egui::CollapsingHeader::new("Lua obfuscators").show(ui, |ui| {
                ui.add(egui::Label::new("Kryptx peels loadstring layers, decodes XOR/RC4/Base64/hex and string.char/escape tricks without running the code, and fingerprints MoonSec, IronBrew, Prometheus, Luraph and others. Virtual-machine obfuscators are identified and partly unwrapped; the AI helps with the rest.").wrap());
            });
            egui::CollapsingHeader::new("Files are not showing").show(ui, |ui| {
                ui.add(egui::Label::new("Android 11+ hides /sdcard until you allow 'All files access'. Open Settings > Permissions & storage > Grant, switch it on for Kryptx, then return.").wrap());
            });
            egui::CollapsingHeader::new("Keyboard covers the input").show(ui, |ui| {
                ui.add(egui::Label::new("Auto-fit handles this. If your device behaves differently, turn off Auto-fit in Settings and adjust the keyboard lift slider.").wrap());
            });
        });
    }

    // ---------------- About ----------------
    pub(super) fn page_about(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(10.0);
            ui.label(RichText::new("{ ||| }  Kryptx").strong().size(28.0).color(p.accent));
            ui.label(format!("Version {VERSION}"));
            ui.label(RichText::new("Lua decryption & reverse engineering with an AI agent. Written in Rust; the AI engine is bundled Python run by an embedded interpreter - nothing else to install.").color(p.dim));
            ui.add_space(8.0);
            ui.label(format!("Engine: {}", ai_bridge::runtime_name()));
            ui.label(format!("Repository: github.com/{}", self.cfg.repo));
            ui.horizontal(|ui| {
                if ui.button("Open GitHub").clicked() {
                    crate::android_perm::open_url(&format!("https://github.com/{}", self.cfg.repo));
                }
                if ui.button("Terms & Privacy").clicked() {
                    self.page = Page::Terms;
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Use only on software you own or are authorised to analyse.").small().color(p.dim));
        });
    }
}
