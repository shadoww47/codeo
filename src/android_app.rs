//! Discord-style egui UI. All heavy work runs on worker threads (std::thread + mpsc).

use crate::{ai_bridge, config::{self, Config}, deobf, embedded_src, legal, lua_crypto, lua_inspector, termux, tools, util};
use egui::{Color32, RichText, Rounding, Stroke};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(PartialEq, Clone, Copy)]
enum Tab { Analyzer, Files, Ai, Lua, Diff, Search, Source, Termux, Legal, Settings }

const RAIL: &[(Tab, &str, &str)] = &[
    (Tab::Analyzer, "🛡", "Analyzer"), (Tab::Files, "📁", "Files"), (Tab::Ai, "AI", "AI Engine"),
    (Tab::Lua, "🌙", "Lua & Deobf Lab"), (Tab::Diff, "Δ", "Diff"), (Tab::Search, "🔎", "Regex Search"),
    (Tab::Source, "RS", "Built-in Source"), (Tab::Termux, "💻", "Termux Bridge"), (Tab::Legal, "§", "Privacy / Terms"),
    (Tab::Settings, "⚙", "Custom UI"),
];
/// (name, implemented in this Lua-focused build)
const CHANNELS: &[(&str, bool)] = &[
    ("overview", true), ("attack-surface", false), ("manifest", false), ("dex-api", false), ("native-elf", false),
    ("masvs-audit", false), ("yara-secrets", true), ("embedded-lua", true), ("hex-peek", true),
    ("archive-explorer", true), ("frida-hooks", false), ("apk-repacker", false),
];

#[derive(Clone, Copy)]
struct Theme { rail: Color32, side: Color32, main: Color32, card: Color32, accent: Color32, text: Color32 }

fn theme(name: &str) -> Theme {
    let c = |r, g, b| Color32::from_rgb(r, g, b);
    match name {
        "Discord Dark" => Theme { rail: c(0x1E, 0x1F, 0x22), side: c(0x2B, 0x2D, 0x31), main: c(0x31, 0x33, 0x38), card: c(0x23, 0x25, 0x29), accent: c(0x58, 0x65, 0xF2), text: c(0xDB, 0xDE, 0xE1) },
        "Neon Cyber" => Theme { rail: c(0x0B, 0x0B, 0x1A), side: c(0x12, 0x12, 0x2B), main: c(0x0F, 0x0F, 0x24), card: c(0x18, 0x18, 0x38), accent: c(0x00, 0xF0, 0xFF), text: c(0xE0, 0xF7, 0xFF) },
        "Matrix Green" => Theme { rail: c(0x00, 0x0A, 0x00), side: c(0x03, 0x14, 0x03), main: c(0x00, 0x10, 0x00), card: c(0x04, 0x1C, 0x04), accent: c(0x00, 0xFF, 0x41), text: c(0xB6, 0xFF, 0xC4) },
        _ => Theme { rail: c(0x0D, 0x0D, 0x0C), side: c(0x16, 0x16, 0x15), main: c(0x1B, 0x1B, 0x1A), card: c(0x22, 0x22, 0x20), accent: c(0xF4, 0x23, 0x28), text: c(0xF8, 0xF8, 0xEC) },
    }
}
const THEMES: [&str; 4] = ["Discord Dark", "Kryptx OLED", "Neon Cyber", "Matrix Green"];

struct Card { icon: &'static str, title: String, color: Color32, body: String }
enum Msg { Card(Card), Ai(String), Status(String), Decoded(Vec<u8>) }

pub struct KryptxApp {
    cfg: Config, tab: Tab, channel: usize, drawer: bool,
    file: Option<PathBuf>, data: Vec<u8>, feed: Vec<Card>, recent: Vec<PathBuf>,
    tx: Sender<Msg>, rx: Receiver<Msg>, busy: bool, status: String, filter: String,
    dir: PathBuf, fsearch: String,
    ai_prompt: String, ai_out: String, ai_agent: bool,
    lua_in: String, lua_out: String, method: String, key: String,
    pattern: String, diff_a: String, diff_b: String, src_idx: usize,
}

impl KryptxApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = Config::load();
        cc.egui_ctx.set_zoom_factor(cfg.zoom);
        let (tx, rx) = channel();
        let start = if cfg!(target_os = "android") { PathBuf::from("/sdcard") } else { PathBuf::from(".") };
        Self {
            cfg, tab: Tab::Analyzer, channel: 0, drawer: false, file: None, data: vec![], feed: vec![], recent: vec![],
            tx, rx, busy: false, status: "Drop or open a file".into(), filter: String::new(), dir: start, fsearch: String::new(),
            ai_prompt: String::new(), ai_out: String::new(), ai_agent: true, lua_in: String::new(), lua_out: String::new(),
            method: "xor".into(), key: String::new(), pattern: String::new(), diff_a: String::new(), diff_b: String::new(), src_idx: 0,
        }
    }

    fn spawn<F: FnOnce() -> Msg + Send + 'static>(&mut self, ctx: &egui::Context, label: &str, f: F) {
        self.busy = true;
        self.status = format!("{label}…");
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let m = f();
            let _ = tx.send(m);
            ctx.request_repaint();
        });
    }

    fn open(&mut self, ctx: &egui::Context, p: PathBuf) {
        match std::fs::read(&p) {
            Ok(d) => {
                self.status = format!("{} · {} bytes", p.display(), d.len());
                self.recent.retain(|r| r != &p);
                self.recent.insert(0, p.clone());
                self.recent.truncate(8);
                if d.len() < 4_000_000 && util::printable_ratio(&d) > 0.9 {
                    self.lua_in = String::from_utf8_lossy(&d).into_owned();
                }
                self.data = d;
                self.file = Some(p);
                self.tab = Tab::Analyzer;
                self.run_channel(ctx);
            }
            Err(e) => self.status = format!("open failed: {e}"),
        }
    }

    fn run_channel(&mut self, ctx: &egui::Context) {
        let Some(path) = self.file.clone() else { return };
        let data = self.data.clone();
        let name = CHANNELS[self.channel].0;
        let (title, color, icon): (String, Color32, &'static str) = (format!("#{name}"), theme(&self.cfg.theme).accent, "🛡");
        let is_zip = data.starts_with(b"PK");
        match name {
            "overview" | "embedded-lua" => self.spawn(ctx, "Scanning", move || {
                let mut body = String::new();
                if is_zip {
                    match lua_inspector::scan_zip_for_lua(&path) {
                        Ok(l) if !l.is_empty() => {
                            body += &format!("{} embedded Lua file(s)\n", l.len());
                            for (n, d) in l.iter().take(40) {
                                let i = lua_inspector::inspect(d);
                                body += &format!("\n▸ {n}  [{} · risk {}]\n", i.kind, i.risk);
                            }
                        }
                        Ok(_) => body += "No .lua/.luac files inside this archive.\n",
                        Err(e) => body += &format!("zip error: {e}\n"),
                    }
                } else {
                    body = tools::lua_lab_report(&data).0;
                }
                Msg::Card(Card { icon: "🌙", title, color, body })
            }),
            "hex-peek" => {
                let body = hexdump(&data[..data.len().min(512)]);
                self.feed.push(Card { icon: "🔎", title, color, body });
            }
            "archive-explorer" => {
                let body = zip_listing(&path).unwrap_or_else(|e| e);
                self.feed.push(Card { icon: "📁", title, color, body });
            }
            "yara-secrets" => self.spawn(ctx, "Scanning secrets", move || {
                let pat = r#"(?i)(api[_-]?key|secret|token|passwd|password)\s*[=:]\s*['"][^'"]{6,}['"]|AKIA[0-9A-Z]{16}|https?://[^\s'"]+"#;
                let body = tools::regex_search(pat, &path).unwrap_or_else(|e| e);
                Msg::Card(Card { icon, title, color, body })
            }),
            other => self.feed.push(Card { icon: "⏳", title: format!("#{other}"), color: Color32::GRAY, body: "Not part of the Lua-focused v1.0 build (APK static modules are planned for a later phase).".into() }),
        }
        let _ = icon;
    }

    fn pump(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            self.busy = false;
            match m {
                Msg::Card(c) => { self.feed.push(c); self.status = "Done".into(); }
                Msg::Ai(s) => { self.ai_out = s; self.status = "AI finished".into(); }
                Msg::Status(s) => self.status = s,
                Msg::Decoded(b) => { self.lua_out = String::from_utf8_lossy(&b).into_owned(); self.status = "Done".into(); }
            }
            ctx.request_repaint();
        }
    }
}

fn hexdump(d: &[u8]) -> String {
    d.chunks(16).enumerate().map(|(i, c)| {
        let h: String = c.iter().map(|b| format!("{b:02x} ")).collect();
        let a: String = c.iter().map(|&b| if (32..127).contains(&b) { b as char } else { '.' }).collect();
        format!("{:06x}  {:<48} {a}\n", i * 16, h)
    }).collect()
}

fn zip_listing(p: &std::path::Path) -> Result<String, String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(p).map_err(|e| e.to_string())?).map_err(|e| format!("not a zip/apk: {e}"))?;
    let mut s = format!("{} entries\n", z.len());
    for i in 0..z.len().min(400) {
        if let Ok(e) = z.by_index(i) { s += &format!("{:>9}  {}\n", e.size(), e.name()); }
    }
    Ok(s)
}

fn copy_btn(ui: &mut egui::Ui, text: &str) {
    if ui.small_button("⧉ copy").clicked() { ui.ctx().copy_text(text.to_string()); }
}

impl eframe::App for KryptxApp {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        self.pump(ctx);
        let th = theme(&self.cfg.theme);
        let mut v = egui::Visuals::dark();
        v.panel_fill = th.main;
        v.override_text_color = Some(th.text);
        v.widgets.inactive.rounding = Rounding::same(6.0);
        v.selection.bg_fill = th.accent;
        ctx.set_visuals(v);

        // Consent gate
        if !self.cfg.consent {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.add_space(self.cfg.safe_top);
                ui.heading(RichText::new("Kryptx v1.0").color(th.accent));
                ui.label("Privacy, Terms & Safety");
                ui.separator();
                ui.label(legal::CONSENT);
                ui.add_space(12.0);
                if ui.add(egui::Button::new("I understand and accept").fill(th.accent)).clicked() {
                    self.cfg.consent = true;
                    self.cfg.save();
                }
            });
            return;
        }

        // Drag & drop
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if let Some(p) = dropped.into_iter().find_map(|f| f.path) { self.open(ctx, p); }
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());

        let wide = ctx.screen_rect().width() >= 680.0;
        egui::TopBottomPanel::top("safe_top").exact_height(self.cfg.safe_top).frame(egui::Frame::none().fill(th.rail)).show(ctx, |_| {});
        egui::TopBottomPanel::bottom("status").exact_height(24.0 + self.cfg.safe_bottom)
            .frame(egui::Frame::none().fill(th.rail).inner_margin(egui::Margin::symmetric(8.0, 4.0))).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.busy { ui.spinner(); }
                    ui.label(RichText::new(&self.status).small());
                });
            });

        egui::SidePanel::left("rail").exact_width(54.0).resizable(false)
            .frame(egui::Frame::none().fill(th.rail).inner_margin(egui::Margin::symmetric(6.0, 8.0))).show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (t, icon, tip) in RAIL {
                        let sel = self.tab == *t;
                        let b = egui::Button::new(RichText::new(*icon).size(18.0).strong())
                            .min_size(egui::vec2(40.0, 40.0)).rounding(Rounding::same(if sel { 12.0 } else { 20.0 }))
                            .fill(if sel { th.accent } else { th.side });
                        if ui.add(b).on_hover_text(*tip).clicked() { self.tab = *t; }
                        ui.add_space(4.0);
                    }
                });
            });

        if self.tab == Tab::Analyzer && (wide || self.drawer) {
            egui::SidePanel::left("channels").exact_width(185.0).resizable(false)
                .frame(egui::Frame::none().fill(th.side).inner_margin(egui::Margin::same(8.0))).show(ctx, |ui| {
                    ui.label(RichText::new("KRYPTX ANALYZER").small().strong());
                    ui.add_space(6.0);
                    let mut clicked = None;
                    for (i, (n, ok)) in CHANNELS.iter().enumerate() {
                        let txt = RichText::new(format!("# {n}")).color(if *ok { th.text } else { Color32::GRAY });
                        if ui.selectable_label(self.channel == i, txt).clicked() { clicked = Some(i); }
                    }
                    if let Some(i) = clicked { self.channel = i; self.drawer = false; self.run_channel(ctx); }
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                        ui.label(RichText::new("● Kryptx").color(Color32::from_rgb(0x23, 0xA5, 0x59)).strong());
                        ui.label(RichText::new("v1.0 • Pure Rust").small());
                    });
                });
        }

        egui::CentralPanel::default().frame(egui::Frame::none().fill(th.main).inner_margin(egui::Margin::same(10.0))).show(ctx, |ui| {
            match self.tab {
                Tab::Analyzer => self.ui_analyzer(ui, ctx, th, wide),
                Tab::Files => self.ui_files(ui, ctx, th),
                Tab::Ai => self.ui_ai(ui, ctx, th),
                Tab::Lua => self.ui_lua(ui, ctx, th),
                Tab::Diff => self.ui_diff(ui),
                Tab::Search => self.ui_search(ui, ctx),
                Tab::Source => self.ui_source(ui),
                Tab::Termux => self.ui_termux(ui),
                Tab::Legal => { egui::ScrollArea::vertical().show(ui, |ui| { ui.label(legal::CONSENT); for n in ["PRIVACY_POLICY.md", "TERMS_OF_SERVICE.md", "SECURITY.md"] { if let Some((_, b)) = embedded_src::FILES.iter().find(|(f, _)| *f == n) { ui.separator(); ui.monospace(*b); } } }); }
                Tab::Settings => self.ui_settings(ui, ctx),
            }
        });

        if hovering {
            egui::Area::new("drop".into()).order(egui::Order::Foreground).fixed_pos(egui::pos2(0.0, 0.0)).show(ctx, |ui| {
                let r = ctx.screen_rect();
                ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(190));
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "Drop file to analyze", egui::FontId::proportional(24.0), th.accent);
            });
        }
    }
}

impl KryptxApp {
    fn ui_analyzer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, th: Theme, wide: bool) {
        ui.horizontal(|ui| {
            if !wide && ui.button("☰").clicked() { self.drawer = !self.drawer; }
            ui.heading(format!("# {}", CHANNELS[self.channel].0));
        });
        if self.file.is_none() {
            ui.label("No file loaded. Drop a file, or use 📁 Files. Recent:");
        }
        let mut open = None;
        for r in &self.recent { if ui.link(r.display().to_string()).clicked() { open = Some(r.clone()); } }
        if let Some(p) = open { self.open(ctx, p); }
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("filter cards…").desired_width(f32::INFINITY));
        egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
            for c in self.feed.iter().filter(|c| self.filter.is_empty() || c.body.to_lowercase().contains(&self.filter.to_lowercase()) || c.title.contains(&self.filter)) {
                egui::Frame::none().fill(th.card).rounding(Rounding::same(8.0)).inner_margin(egui::Margin::same(10.0)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(c.icon).size(18.0).background_color(c.color));
                        ui.label(RichText::new(&c.title).color(c.color).strong());
                        ui.label(RichText::new(" BOT ").small().background_color(th.accent));
                        copy_btn(ui, &c.body);
                    });
                    ui.add(egui::Label::new(RichText::new(&c.body).monospace().size(12.0)).wrap());
                });
                ui.add_space(6.0);
            }
        });
    }

    fn ui_files(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, th: Theme) {
        ui.horizontal(|ui| {
            if ui.button("⬆").clicked() { if let Some(p) = self.dir.parent() { self.dir = p.to_path_buf(); } }
            ui.label(RichText::new(self.dir.display().to_string()).small());
        });
        ui.add(egui::TextEdit::singleline(&mut self.fsearch).hint_text("search files…").desired_width(f32::INFINITY));
        let mut go = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for e in tools::list_dir(&self.dir).into_iter().filter(|e| self.fsearch.is_empty() || e.name.to_lowercase().contains(&self.fsearch.to_lowercase())) {
                ui.horizontal(|ui| {
                    let col = match e.badge { "DIR" => Color32::from_rgb(0x58, 0x65, 0xF2), "LUA" => th.accent, "APK" => Color32::from_rgb(0x3D, 0xDC, 0x84), "SO" => Color32::from_rgb(0xFA, 0xA6, 0x1A), _ => Color32::GRAY };
                    ui.label(RichText::new(format!(" {} ", e.badge)).small().strong().background_color(col).color(Color32::BLACK));
                    let d = e.path.clone();
                    if ui.link(&e.name).clicked() { go = Some((d, e.is_dir)); }
                });
            }
        });
        if let Some((p, is_dir)) = go { if is_dir { self.dir = p; } else { self.open(ctx, p); } }
    }

    fn ui_lua(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, _th: Theme) {
        ui.heading("🌙 Lua & Deobf Lab");
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("m").selected_text(&self.method).show_ui(ui, |ui| {
                for m in ["xor", "rc4", "xor-b64", "rc4-b64"] { ui.selectable_value(&mut self.method, m.to_string(), m); }
            });
            ui.add(egui::TextEdit::singleline(&mut self.key).hint_text("key (text or 0xHEX)").desired_width(140.0));
        });
        let input = self.lua_in.clone().into_bytes();
        let (method, key) = (self.method.clone(), self.key.clone());
        ui.horizontal_wrapped(|ui| {
            if ui.button("🔓 Auto-decrypt").clicked() {
                let d = if input.is_empty() { self.data.clone() } else { input.clone() };
                self.spawn(ctx, "Decrypting", move || { let (t, p) = lua_crypto::auto_decrypt(&d); let _ = t; Msg::Decoded(p) });
            }
            if ui.button("🔑 Decrypt w/ key").clicked() {
                let d = input.clone();
                self.spawn(ctx, "Decrypting", move || match lua_crypto::decrypt_with_key(&d, &method, &key) { Ok(p) => Msg::Decoded(p), Err(e) => Msg::Status(e) });
            }
            if ui.button("🔒 Encrypt").clicked() {
                let d = input.clone(); let (m, k) = (self.method.clone(), self.key.clone());
                self.spawn(ctx, "Encrypting", move || match lua_crypto::encrypt_lua(&d, m.split('-').next().unwrap_or("xor"), &k) { Ok(s) => Msg::Decoded(s.into_bytes()), Err(e) => Msg::Status(e) });
            }
            if ui.button("🧹 Deobfuscate").clicked() {
                let d = self.lua_in.clone();
                self.spawn(ctx, "Deobfuscating", move || { let r = deobf::run_all(&d); Msg::Decoded(format!("-- {}\n{}", r.steps.join("\n-- "), r.output).into_bytes()) });
            }
            if ui.button("🔍 Inspect").clicked() {
                let d = input.clone();
                self.spawn(ctx, "Inspecting", move || Msg::Decoded(lua_inspector::inspect(&d).render().into_bytes()));
            }
        });
        ui.label("Input");
        ui.add(egui::TextEdit::multiline(&mut self.lua_in).code_editor().desired_rows(8).desired_width(f32::INFINITY));
        ui.horizontal(|ui| {
            ui.label("Output");
            copy_btn(ui, &self.lua_out);
            if ui.small_button("💾 save").clicked() {
                let p = config::export_dir().join("kryptx_output.lua");
                self.status = match std::fs::write(&p, &self.lua_out) { Ok(_) => format!("saved {}", p.display()), Err(e) => e.to_string() };
            }
            if ui.small_button("→ AI").clicked() { self.ai_prompt = format!("Explain and continue deobfuscating:\n{}", util::short(&self.lua_out, 4000)); self.tab = Tab::Ai; }
        });
        egui::ScrollArea::vertical().show(ui, |ui| { ui.add(egui::TextEdit::multiline(&mut self.lua_out).code_editor().desired_width(f32::INFINITY)); });
    }

    fn ui_ai(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, _th: Theme) {
        ui.heading("AI Engine (Python)");
        ui.label(RichText::new(format!("runtime: {}", ai_bridge::runtime_name())).small());
        egui::ComboBox::from_id_salt("prov").selected_text(&self.cfg.provider).show_ui(ui, |ui| {
            for p in ["nvidia", "groq", "openrouter", "openai", "custom"] {
                if ui.selectable_value(&mut self.cfg.provider, p.to_string(), p).clicked() {
                    let (e, m) = config::preset(p);
                    self.cfg.endpoint = e.into(); self.cfg.model = m.into();
                }
            }
        });
        ui.add(egui::TextEdit::singleline(&mut self.cfg.endpoint).hint_text("endpoint").desired_width(f32::INFINITY));
        ui.add(egui::TextEdit::singleline(&mut self.cfg.model).hint_text("model").desired_width(f32::INFINITY));
        ui.add(egui::TextEdit::singleline(&mut self.cfg.api_key).password(true).hint_text("API key").desired_width(f32::INFINITY));
        ui.checkbox(&mut self.ai_agent, "Agent mode: AI may write & run scripts in the sandbox folder");
        ui.checkbox(&mut self.cfg.allow_install, "Approve tool/package installs requested by the AI");
        if ui.small_button("💾 save settings").clicked() { self.cfg.save(); self.status = "settings saved".into(); }
        ui.add(egui::TextEdit::multiline(&mut self.ai_prompt).hint_text("Ask or give a task… e.g. “decrypt this file”").desired_rows(3).desired_width(f32::INFINITY));
        ui.horizontal_wrapped(|ui| {
            let files: Vec<PathBuf> = self.file.iter().cloned().collect();
            let (cfg, agent) = (self.cfg.clone(), self.ai_agent);
            let mut run: Option<(String, bool)> = None;
            if ui.button("▶ Send").clicked() { run = Some((self.ai_prompt.clone(), agent)); }
            if ui.button("🛡 Audit Current APK").clicked() { run = Some((ai_bridge::audit_prompt().into(), false)); }
            if ui.button("🌙 Explain Current Lua").clicked() { run = Some((ai_bridge::explain_prompt().into(), false)); }
            if let Some((p, ag)) = run {
                self.cfg.save();
                self.spawn(ctx, "AI working", move || Msg::Ai(ai_bridge::run_ai(&cfg, &p, &files, ag).unwrap_or_else(|e| format!("error: {e}"))));
            }
            if ui.button("📤 Export Termux AI Runner").clicked() {
                self.status = match &self.file {
                    Some(f) => match ai_bridge::export_termux_runner(&self.cfg, f, &self.ai_prompt) {
                        Ok(p) => { ui.ctx().copy_text(format!("bash {}", p.display())); format!("saved {} (run command copied)", p.display()) }
                        Err(e) => e,
                    },
                    None => "open a file first".into(),
                };
            }
        });
        ui.separator();
        copy_btn(ui, &self.ai_out);
        egui::ScrollArea::vertical().show(ui, |ui| { ui.add(egui::Label::new(RichText::new(&self.ai_out).monospace().size(12.0)).wrap()); });
    }

    fn ui_diff(&mut self, ui: &mut egui::Ui) {
        ui.heading("Δ Diff");
        ui.add(egui::TextEdit::singleline(&mut self.diff_a).hint_text("path A").desired_width(f32::INFINITY));
        ui.add(egui::TextEdit::singleline(&mut self.diff_b).hint_text("path B").desired_width(f32::INFINITY));
        if ui.button("Compare").clicked() {
            let rd = |p: &str| std::fs::read(p).map(|d| String::from_utf8_lossy(&d).into_owned()).map_err(|e| e.to_string());
            self.lua_out = match (rd(&self.diff_a), rd(&self.diff_b)) { (Ok(a), Ok(b)) => tools::simple_diff(&a, &b), (Err(e), _) | (_, Err(e)) => e };
        }
        egui::ScrollArea::vertical().show(ui, |ui| { ui.monospace(&self.lua_out); });
    }

    fn ui_search(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("🔎 Regex Search");
        ui.add(egui::TextEdit::singleline(&mut self.pattern).hint_text("regex").desired_width(f32::INFINITY));
        if ui.button("Search current file / APK Lua").clicked() {
            if let Some(p) = self.file.clone() {
                let pat = self.pattern.clone();
                let tc = theme(&self.cfg.theme).accent;
                self.spawn(ctx, "Searching", move || Msg::Card(Card { icon: "🔎", title: format!("search /{pat}/"), color: tc, body: tools::regex_search(&pat, &p).unwrap_or_else(|e| e) }));
                self.tab = Tab::Analyzer;
            } else { self.status = "open a file first".into(); }
        }
    }

    fn ui_source(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("src").selected_text(embedded_src::FILES[self.src_idx].0).show_ui(ui, |ui| {
                for (i, (n, _)) in embedded_src::FILES.iter().enumerate() { ui.selectable_value(&mut self.src_idx, i, *n); }
            });
            if ui.button("Export all").clicked() { self.status = embedded_src::export_all().unwrap_or_else(|e| e); }
            copy_btn(ui, embedded_src::FILES[self.src_idx].1);
        });
        egui::ScrollArea::both().show(ui, |ui| { ui.add(egui::Label::new(RichText::new(embedded_src::FILES[self.src_idx].1).monospace().size(11.0))); });
    }

    fn ui_termux(&mut self, ui: &mut egui::Ui) {
        ui.heading("💻 Termux Bridge");
        ui.label("Writes helper scripts and the AI engine to your Download folder.");
        if ui.button("Export all scripts").clicked() {
            let d = config::export_dir();
            let r = ai_bridge::extract_engine().and_then(|_| {
                for (n, b) in [("kryptx_termux.sh", termux::SETUP_SCRIPT), ("kryptx_pull_installed.sh", termux::PULL_INSTALLED), ("kryptx_vt.sh", termux::VT_HELPER)] {
                    std::fs::write(d.join(n), b).map_err(|e| e.to_string())?;
                }
                Ok(d.clone())
            });
            self.status = match r { Ok(p) => format!("exported to {}", p.display()), Err(e) => e };
        }
        ui.separator();
        ui.label("Commands to paste into Termux:");
        for c in ["bash /sdcard/Download/kryptx_termux.sh", "bash /sdcard/Download/kryptx_pull_installed.sh com.example.app", "bash /sdcard/Download/kryptx_ai_run.sh"] {
            ui.horizontal(|ui| { copy_btn(ui, c); ui.monospace(c); });
        }
    }

    fn ui_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("⚙ Custom UI Studio");
        for t in THEMES { if ui.selectable_label(self.cfg.theme == t, t).clicked() { self.cfg.theme = t.into(); self.cfg.save(); } }
        if ui.add(egui::Slider::new(&mut self.cfg.zoom, 0.7..=1.6).text("UI zoom")).changed() { ctx.set_zoom_factor(self.cfg.zoom); }
        ui.add(egui::Slider::new(&mut self.cfg.safe_top, 0.0..=80.0).text("Top safe area"));
        ui.add(egui::Slider::new(&mut self.cfg.safe_bottom, 0.0..=80.0).text("Bottom safe area"));
        if ui.button("💾 Save").clicked() { self.cfg.save(); self.status = "saved".into(); }
    }
}

#[allow(dead_code)]
fn _stroke() -> Stroke { Stroke::new(1.0_f32, Color32::GRAY) }
