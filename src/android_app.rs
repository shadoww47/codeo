//! Terminal-style chat (Claude-Code-like) with a slide-out file drawer.
//! Every message goes to the AI agent; slash commands run the Rust engines instantly.
//! All work happens on worker threads; the UI only appends lines.

use crate::{ai_bridge, binfo, cli, config::{self, Config}, legal, tools};
use egui::{Color32, FontId, RichText, Rounding};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

const BG: Color32 = Color32::from_rgb(0x0D, 0x0D, 0x0C);
const PANEL: Color32 = Color32::from_rgb(0x16, 0x16, 0x15);
const ACCENT: Color32 = Color32::from_rgb(0xEF, 0x5C, 0x2C);
const GOLD: Color32 = Color32::from_rgb(0xFF, 0xD0, 0x6B);
const CREAM: Color32 = Color32::from_rgb(0xF8, 0xF8, 0xEC);
const DIM: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x84);
const RED: Color32 = Color32::from_rgb(0xF0, 0x47, 0x47);
const GREEN: Color32 = Color32::from_rgb(0x3D, 0xDC, 0x84);

const HELP: &str = "Just type to talk to the AI agent - it reads the attached file, runs tools and answers.\n\
Files:    /open <path|last>   /files (drawer)   /new (forget chat)   /clear\n\
Analyse:  /inspect  /deobf  /decrypt [xor|rc4|xor-b64|rc4-b64 KEY]  /encrypt <xor|rc4> KEY\n\
          /strings [min]  /hex [offset len]  /elf  /apk\n\
Output:   /save [name]   /copy\n\
AI:       /provider nvidia|groq|openrouter|openai|custom   /model <id>   /endpoint <url>\n\
          /key <api key>   /install on|off\n\
Screen:   /zoom 1.2   /kb <points> (lift prompt above keyboard)   /safe <top> <bottom>\n\
Other:    /status  /privacy  /help";

const CHIPS: &[(&str, &str)] = &[("Files", "/files"), ("Inspect", "/inspect"), ("Deobf", "/deobf"), ("Decrypt", "/decrypt"), ("Hex", "/hex"), ("Strings", "/strings"), ("Help", "/help")];

#[derive(Clone, Copy, PartialEq)]
enum Kind { User, Text, Tool, Result, Out, Info, Error, Banner }

struct Line { kind: Kind, text: String }

enum Msg { Chunk(String), Local(String), Done(Option<String>) }

pub struct KryptxApp {
    cfg: Config,
    lines: Vec<Line>,
    partial: String,
    input: String,
    busy: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    file: Option<PathBuf>,
    transcript: String,
    last_written: Option<PathBuf>,
    // drawer
    drawer: bool,
    dir: PathBuf,
    path_edit: String,
    fsearch: String,
    only_interesting: bool,
    all_files: bool,
    input_focused: bool,
}

fn classify(l: &str) -> Kind {
    if l.starts_with("● ") {
        Kind::Tool
    } else if l.starts_with("  └") || l.starts_with("    ") {
        Kind::Result
    } else if l.starts_with("! ") {
        Kind::Error
    } else {
        Kind::Text
    }
}

fn parse_num(s: &str) -> Option<usize> {
    match s.strip_prefix("0x") {
        Some(h) => usize::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
}

impl KryptxApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = Config::load();
        cc.egui_ctx.set_zoom_factor(cfg.zoom);
        let (tx, rx) = channel();
        let start = if cfg!(target_os = "android") { PathBuf::from("/sdcard/Download") } else { PathBuf::from(".") };
        let mut app = Self {
            cfg, lines: vec![], partial: String::new(), input: String::new(), busy: false, tx, rx, file: None,
            transcript: String::new(), last_written: None, drawer: false, path_edit: start.display().to_string(), dir: start,
            fsearch: String::new(), only_interesting: true, all_files: crate::android_perm::has_all_files_access(), input_focused: false,
        };
        app.banner();
        app
    }

    fn banner(&mut self) {
        self.push(Kind::Banner, "{ ||| }  Kryptx v1.0");
        self.push(Kind::Info, "AI terminal for Lua deobfuscation & reverse engineering (Lua, APK, DEX, ELF, any file)");
        self.push(Kind::Info, "Tap Files to attach a file, then just ask. /help lists commands.");
        if self.cfg.api_key.is_empty() && self.cfg.provider != "custom" {
            self.push(Kind::Error, "! No API key yet. Run: /key <your key>   (provider: /provider nvidia|groq|openrouter|openai)");
        }
    }

    fn push(&mut self, kind: Kind, text: &str) {
        self.lines.push(Line { kind, text: text.to_string() });
        if self.lines.len() > 4000 {
            self.lines.drain(..1000);
        }
    }

    fn pump(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Chunk(s) => {
                    self.transcript.push_str(&s);
                    self.partial.push_str(&s);
                    while let Some(i) = self.partial.find('\n') {
                        let line: String = self.partial.drain(..=i).collect();
                        let line = line.trim_end_matches(['\n', '\r']).to_string();
                        let k = classify(&line);
                        self.push(k, &line);
                    }
                }
                Msg::Local(s) => {
                    for l in s.lines() {
                        let k = if l.starts_with("! ") { Kind::Error } else { Kind::Out };
                        self.push(k, l);
                        if let Some(p) = l.strip_prefix("wrote ") {
                            let p = p.split(" (").next().unwrap_or(p).trim();
                            self.last_written = Some(PathBuf::from(p));
                        }
                    }
                    self.transcript = s;
                    self.busy = false;
                    if self.last_written.is_some() {
                        self.push(Kind::Info, "tip: /open last  to load the output file");
                    }
                }
                Msg::Done(err) => {
                    if !self.partial.is_empty() {
                        let p = std::mem::take(&mut self.partial);
                        let k = classify(&p);
                        self.push(k, p.trim_end());
                    }
                    if let Some(e) = err {
                        self.push(Kind::Error, &format!("! {e}"));
                    }
                    self.busy = false;
                }
            }
            ctx.request_repaint();
        }
    }

    fn open_file(&mut self, p: PathBuf) {
        if p.is_dir() {
            self.path_edit = p.display().to_string();
            self.dir = p;
            self.drawer = true;
            return;
        }
        match std::fs::File::open(&p).and_then(|mut f| {
            use std::io::Read;
            let size = f.metadata()?.len();
            let mut head = vec![0u8; 4096];
            let n = f.read(&mut head)?;
            head.truncate(n);
            Ok((size, head))
        }) {
            Ok((size, head)) => {
                let kind = binfo::sniff(&head);
                self.push(Kind::Info, &format!("attached {}  ({}, {} bytes)", p.display(), binfo::describe(kind), size));
                let hint = match kind {
                    "zip" => "try /apk or ask: \"what does this app do?\"",
                    "elf" => "try /elf",
                    "text" | "lua-bytecode" | "luajit-bytecode" => "try /deobf or ask: \"decrypt this\"",
                    _ => "try /inspect or /hex",
                };
                self.push(Kind::Info, hint);
                self.file = Some(p);
            }
            Err(e) => self.push(Kind::Error, &format!("! cannot open {}: {e}", p.display())),
        }
    }

    fn run_local(&mut self, ctx: &egui::Context, args: Vec<String>) {
        self.busy = true;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Local(cli::exec_args(&args)));
            ctx.request_repaint();
        });
    }

    fn ask_ai(&mut self, ctx: &egui::Context, prompt: String) {
        if self.cfg.api_key.is_empty() && self.cfg.provider != "custom" {
            self.push(Kind::Error, "! No API key. Run /key <your key> first (or /provider custom for a local server).");
            return;
        }
        self.busy = true;
        self.transcript.clear();
        let (cfg, file, tx, ctx) = (self.cfg.clone(), self.file.clone(), self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let (t2, c2) = (tx.clone(), ctx.clone());
            let r = ai_bridge::run_agent(&cfg, &prompt, file.as_deref(), move |chunk| {
                let _ = t2.send(Msg::Chunk(chunk));
                c2.request_repaint();
            });
            let _ = tx.send(Msg::Done(r.err()));
            ctx.request_repaint();
        });
    }

    fn submit(&mut self, ctx: &egui::Context) {
        let text = self.input.trim().to_string();
        if text.is_empty() || self.busy {
            return;
        }
        self.input.clear();
        self.push(Kind::User, &text);
        match text.strip_prefix('/') {
            Some(cmd) => self.slash(ctx, cmd),
            None => self.ask_ai(ctx, text),
        }
    }

    fn need_file(&mut self) -> Option<String> {
        match &self.file {
            Some(f) => Some(f.display().to_string()),
            None => {
                self.push(Kind::Error, "! No file attached. Use /open <path> or the Files button.");
                None
            }
        }
    }

    fn slash(&mut self, ctx: &egui::Context, cmd: &str) {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        let name = parts.first().copied().unwrap_or("");
        let rest = &parts[1.min(parts.len())..];
        let s = |x: &str| x.to_string();
        match name {
            "help" | "h" | "?" => self.push(Kind::Out, HELP),
            "files" | "f" => self.drawer = !self.drawer,
            "clear" => { self.lines.clear(); self.banner(); }
            "new" => { ai_bridge::reset_session(); self.push(Kind::Info, "conversation reset (sandbox files kept)"); }
            "privacy" => self.push(Kind::Out, legal::CONSENT),
            "open" | "o" => match rest.first() {
                Some(&"last") => match self.last_written.clone() {
                    Some(p) => self.open_file(p),
                    None => self.push(Kind::Error, "! nothing written yet"),
                },
                Some(p) => {
                    let mut pb = PathBuf::from(rest.join(" ").trim().to_string());
                    if !pb.is_absolute() { pb = self.dir.join(&pb); }
                    let _ = p;
                    self.open_file(pb);
                }
                None => self.push(Kind::Error, "! usage: /open <path>"),
            },
            "inspect" | "i" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("inspect"), f]) },
            "deobf" | "d" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("deobf"), f]) },
            "elf" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("elf"), f]) },
            "apk" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("apk"), f]) },
            "decrypt" => if let Some(f) = self.need_file() {
                let a = if rest.len() >= 2 { vec![s("decrypt"), f, s("--method"), s(rest[0]), s("--key"), rest[1..].join(" ")] } else { vec![s("decrypt"), f, s("--auto")] };
                self.run_local(ctx, a);
            },
            "encrypt" => if rest.len() < 2 { self.push(Kind::Error, "! usage: /encrypt <xor|rc4> KEY") } else if let Some(f) = self.need_file() {
                self.run_local(ctx, vec![s("encrypt"), f, s("--method"), s(rest[0]), s("--key"), rest[1..].join(" ")]);
            },
            "strings" => if let Some(f) = self.need_file() {
                let mut a = vec![s("strings"), f];
                if let Some(m) = rest.first().and_then(|x| parse_num(x)) { a.extend([s("--min"), m.to_string()]); }
                self.run_local(ctx, a);
            },
            "hex" => if let Some(f) = self.need_file() {
                let mut a = vec![s("hex"), f];
                if let Some(o) = rest.first().and_then(|x| parse_num(x)) { a.extend([s("--offset"), o.to_string()]); }
                if let Some(l) = rest.get(1).and_then(|x| parse_num(x)) { a.extend([s("--len"), l.to_string()]); }
                self.run_local(ctx, a);
            },
            "save" => {
                let n = rest.first().copied().unwrap_or("kryptx_output.txt");
                let p = config::export_dir().join(Path::new(n).file_name().unwrap_or_default());
                match std::fs::write(&p, &self.transcript) {
                    Ok(_) => self.push(Kind::Info, &format!("saved {}", p.display())),
                    Err(e) => self.push(Kind::Error, &format!("! {e}")),
                }
            }
            "copy" => { ctx.copy_text(self.transcript.clone()); self.push(Kind::Info, "copied last output"); }
            "provider" => match rest.first() {
                Some(p) => {
                    let (e, m) = config::preset(p);
                    self.cfg.provider = p.to_string();
                    self.cfg.endpoint = e.into();
                    self.cfg.model = m.into();
                    self.cfg.save();
                    self.push(Kind::Info, &format!("provider {p} · model {m}"));
                }
                None => self.push(Kind::Error, "! usage: /provider nvidia|groq|openrouter|openai|custom"),
            },
            "model" => if let Some(m) = rest.first() { self.cfg.model = m.to_string(); self.cfg.save(); self.push(Kind::Info, &format!("model {m}")); },
            "endpoint" => if let Some(e) = rest.first() { self.cfg.endpoint = e.to_string(); self.cfg.save(); self.push(Kind::Info, "endpoint saved"); },
            "key" => if let Some(k) = rest.first() { self.cfg.api_key = k.to_string(); self.cfg.save(); self.push(Kind::Info, "API key saved (hidden)"); },
            "install" => {
                self.cfg.allow_install = rest.first() == Some(&"on");
                self.cfg.save();
                self.push(Kind::Info, &format!("AI package installs {}", if self.cfg.allow_install { "ALLOWED" } else { "blocked" }));
            }
            "zoom" => if let Some(z) = rest.first().and_then(|x| x.parse::<f32>().ok()) {
                self.cfg.zoom = z.clamp(0.6, 2.0);
                ctx.set_zoom_factor(self.cfg.zoom);
                self.cfg.save();
            },
            "kb" => if let Some(v) = rest.first().and_then(|x| x.parse::<f32>().ok()) { self.cfg.kb_lift = v.clamp(0.0, 600.0); self.cfg.save(); self.push(Kind::Info, "keyboard lift saved"); },
            "safe" => {
                if let (Some(t), Some(b)) = (rest.first().and_then(|x| x.parse::<f32>().ok()), rest.get(1).and_then(|x| x.parse::<f32>().ok())) {
                    self.cfg.safe_top = t.clamp(0.0, 120.0);
                    self.cfg.safe_bottom = b.clamp(0.0, 120.0);
                    self.cfg.save();
                }
            }
            "status" => {
                let k = if self.cfg.api_key.is_empty() { "not set" } else { "set" };
                let st = format!(
                    "provider {} · model {}\nendpoint {}\napi key {k} · installs {}\nruntime: {}\nfile: {}\nsandbox: {}\noutput: {}\nall-files access: {}",
                    self.cfg.provider, self.cfg.model, self.cfg.endpoint, if self.cfg.allow_install { "allowed" } else { "blocked" },
                    ai_bridge::runtime_name(), self.file.as_ref().map_or("none".into(), |f| f.display().to_string()),
                    config::sandbox_dir().display(), config::export_dir().display(), self.all_files
                );
                self.push(Kind::Out, &st);
            }
            other => self.push(Kind::Error, &format!("! unknown command /{other}  (try /help)")),
        }
    }

    fn render_line(ui: &mut egui::Ui, l: &Line) {
        let (txt, col) = match l.kind {
            Kind::User => (format!("> {}", l.text), ACCENT),
            Kind::Text => (l.text.clone(), CREAM),
            Kind::Tool => (l.text.clone(), GOLD),
            Kind::Result => (l.text.clone(), DIM),
            Kind::Out => (l.text.clone(), CREAM),
            Kind::Info => (l.text.clone(), DIM),
            Kind::Error => (l.text.clone(), RED),
            Kind::Banner => (l.text.clone(), ACCENT),
        };
        if l.kind == Kind::User {
            ui.add_space(8.0);
        }
        let mut rt = RichText::new(txt).monospace().size(13.0).color(col);
        if matches!(l.kind, Kind::User | Kind::Banner) {
            rt = rt.strong();
        }
        if l.kind == Kind::Banner {
            rt = rt.size(18.0);
        }
        ui.add(egui::Label::new(rt).wrap());
    }

    fn drawer_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Files").strong().color(ACCENT));
            if ui.small_button("close").clicked() {
                self.drawer = false;
            }
        });
        if !self.all_files {
            ui.label(RichText::new("All files access is OFF - Android hides /sdcard, so .apk/.lua files will not show.").color(GOLD).small());
            ui.horizontal_wrapped(|ui| {
                if ui.add(egui::Button::new("Grant access").fill(ACCENT)).clicked() {
                    let ok = crate::android_perm::request_all_files_access();
                    self.push(Kind::Info, if ok { "enable 'Allow access to manage all files' for Kryptx, then return" } else { "open Settings > Apps > Kryptx > Permissions > Files > All files" });
                }
                if ui.small_button("I granted it").clicked() {
                    self.all_files = crate::android_perm::has_all_files_access();
                }
            });
        }
        let private = config::data_dir().display().to_string();
        let sandbox = config::sandbox_dir().display().to_string();
        let output = config::export_dir().display().to_string();
        ui.horizontal_wrapped(|ui| {
            for (label, p) in [("Download", "/sdcard/Download"), ("sdcard", "/sdcard"), ("Sandbox", sandbox.as_str()), ("Output", output.as_str()), ("Private", private.as_str())] {
                if ui.small_button(label).clicked() {
                    self.dir = PathBuf::from(p);
                    self.path_edit = p.to_string();
                }
            }
        });
        ui.horizontal(|ui| {
            if ui.small_button("..").clicked() {
                if let Some(p) = self.dir.parent() {
                    self.dir = p.to_path_buf();
                    self.path_edit = self.dir.display().to_string();
                }
            }
            let r = ui.add(egui::TextEdit::singleline(&mut self.path_edit).desired_width(f32::INFINITY));
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let p = PathBuf::from(self.path_edit.trim());
                if p.is_dir() { self.dir = p; } else if p.is_file() { self.open_file(p); }
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.fsearch).hint_text("search").desired_width(110.0));
            ui.checkbox(&mut self.only_interesting, "APK/Lua/DEX/SO/ZIP");
        });
        ui.separator();
        let mut go: Option<(PathBuf, bool)> = None;
        match tools::list_dir(&self.dir) {
            Err(e) => { ui.colored_label(RED, e); }
            Ok(list) => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for e in list.into_iter().filter(|e| (!self.only_interesting || e.is_dir || matches!(e.badge, "APK" | "LUA" | "DEX" | "SO" | "ZIP")) && (self.fsearch.is_empty() || e.name.to_lowercase().contains(&self.fsearch.to_lowercase()))) {
                        ui.horizontal(|ui| {
                            let col = match e.badge { "DIR" => Color32::from_rgb(0x58, 0x65, 0xF2), "LUA" => ACCENT, "APK" => GREEN, "SO" => GOLD, _ => DIM };
                            ui.label(RichText::new(format!(" {} ", e.badge)).small().strong().background_color(col).color(Color32::BLACK));
                            if ui.link(&e.name).clicked() {
                                go = Some((e.path.clone(), e.is_dir));
                            }
                        });
                    }
                });
            }
        }
        if let Some((p, is_dir)) = go {
            if is_dir {
                self.path_edit = p.display().to_string();
                self.dir = p;
            } else {
                self.open_file(p);
                if ui.ctx().screen_rect().width() < 680.0 {
                    self.drawer = false;
                }
            }
        }
    }
}

impl eframe::App for KryptxApp {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        self.pump(ctx);
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.override_text_color = Some(CREAM);
        v.widgets.inactive.rounding = Rounding::same(6.0);
        v.selection.bg_fill = ACCENT;
        ctx.set_visuals(v);

        if !self.cfg.consent {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.add_space(self.cfg.safe_top);
                ui.heading(RichText::new("{ ||| }  Kryptx v1.0").color(ACCENT));
                ui.separator();
                ui.label(legal::CONSENT);
                ui.add_space(12.0);
                if ui.add(egui::Button::new("I understand and accept").fill(ACCENT)).clicked() {
                    self.cfg.consent = true;
                    self.cfg.save();
                }
            });
            return;
        }

        if let Some(p) = ctx.input(|i| i.raw.dropped_files.clone()).into_iter().find_map(|f| f.path) {
            self.open_file(p);
        }
        if !self.all_files && self.drawer {
            self.all_files = crate::android_perm::has_all_files_access();
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }

        egui::TopBottomPanel::top("safe").exact_height(self.cfg.safe_top).frame(egui::Frame::none().fill(PANEL)).show(ctx, |_| {});
        egui::TopBottomPanel::top("header").frame(egui::Frame::none().fill(PANEL).inner_margin(egui::Margin::symmetric(10.0, 6.0))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("☰").clicked() {
                    self.drawer = !self.drawer;
                }
                ui.label(RichText::new("{ ||| } Kryptx").strong().color(ACCENT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.busy {
                        ui.spinner();
                    }
                    let name = self.file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "no file".into());
                    ui.label(RichText::new(util_short(&name, 22)).small().color(if self.file.is_some() { GOLD } else { DIM }));
                });
            });
        });

        let (mut submit, mut chip) = (false, None::<&str>);
        let lift = if self.input_focused { self.cfg.kb_lift } else { 0.0 };
        egui::TopBottomPanel::bottom("input")
            .frame(egui::Frame::none().fill(PANEL).inner_margin(egui::Margin { left: 10.0, right: 10.0, top: 6.0, bottom: self.cfg.safe_bottom + lift }))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (label, cmd) in CHIPS {
                        if ui.small_button(*label).clicked() {
                            chip = Some(*cmd);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(">").monospace().size(16.0).strong().color(ACCENT));
                    let w = (ui.available_width() - 64.0).max(80.0);
                    let r = ui.add(egui::TextEdit::singleline(&mut self.input).hint_text("Ask anything, or /help").font(FontId::monospace(14.0)).desired_width(w));
                    self.input_focused = r.has_focus();
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        submit = true;
                        r.request_focus();
                    }
                    if ui.add(egui::Button::new("Send").fill(ACCENT)).clicked() {
                        submit = true;
                    }
                });
            });
        if let Some(c) = chip {
            self.input = c.to_string();
            submit = true;
        }
        if submit {
            self.submit(ctx);
        }

        if self.drawer {
            let w = (ctx.screen_rect().width() * 0.92).min(320.0);
            egui::SidePanel::left("drawer").exact_width(w).resizable(false).frame(egui::Frame::none().fill(PANEL).inner_margin(egui::Margin::same(8.0))).show(ctx, |ui| self.drawer_ui(ui));
        }

        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::symmetric(10.0, 6.0))).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
                for l in &self.lines {
                    Self::render_line(ui, l);
                }
                if !self.partial.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&self.partial).monospace().size(13.0).color(CREAM)).wrap());
                }
                if self.busy {
                    ui.add_space(4.0);
                    ui.label(RichText::new("working…").monospace().size(12.0).color(DIM));
                }
            });
        });
    }
}

fn util_short(s: &str, n: usize) -> String {
    crate::util::short(s, n)
}
