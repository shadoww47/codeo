//! Kryptx v1.1 - terminal-style AI chat with a drawer menu and pages.
//! Every chat message goes to the AI agent; slash commands run the Rust engines instantly.
//! All slow work runs on worker threads and reports back through a channel.

mod extras;
mod pages;
mod render;

use crate::{ai_bridge, binfo, chats, cli, config::{self, Config}, net, tools};
use egui::{Color32, FontId, RichText, Rounding};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Copy to the real Android clipboard (falls back to egui's).
/// Selected character range of the TextEdit `id` (None when nothing is selected).
fn sel_range(ctx: &egui::Context, id: egui::Id) -> Option<(usize, usize)> {
    let r = egui::TextEdit::load_state(ctx, id)?.cursor.char_range()?;
    let (a, b) = (r.primary.index.min(r.secondary.index), r.primary.index.max(r.secondary.index));
    (a < b).then_some((a, b))
}

fn char_slice(s: &str, a: usize, b: usize) -> String {
    s.chars().skip(a).take(b - a).collect()
}

/// Insert `t` at the text cursor of the TextEdit `id` (replacing a selection) and put the cursor after it.
pub fn insert_at_cursor(ctx: &egui::Context, id: egui::Id, buf: &mut String, t: &str) {
    let n = buf.chars().count();
    let (a, b) = sel_range(ctx, id).or_else(|| egui::TextEdit::load_state(ctx, id).and_then(|s| s.cursor.char_range()).map(|r| (r.primary.index.min(n), r.primary.index.min(n)))).unwrap_or((n, n));
    let (a, b) = (a.min(n), b.min(n));
    let byte = |i: usize| buf.char_indices().nth(i).map(|(b, _)| b).unwrap_or(buf.len());
    let (ba, bb) = (byte(a), byte(b));
    buf.replace_range(ba..bb, t);
    if let Some(mut st) = egui::TextEdit::load_state(ctx, id) {
        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(a + t.chars().count()))));
        st.store(ctx, id);
    }
}

/// Long-press menu for a text box: Paste, Cut, Copy, Select all, Clear. Sets `paste` when Paste is tapped.
pub fn edit_menu(ui: &mut egui::Ui, ctx: &egui::Context, id: egui::Id, buf: &mut String, paste: &mut bool) {
    if ui.button("Paste").clicked() {
        *paste = true;
        ui.close_menu();
    }
    let sel = sel_range(ctx, id);
    if ui.button("Cut").clicked() {
        match sel {
            Some((a, b)) => {
                copy(ctx, char_slice(buf, a, b));
                insert_at_cursor(ctx, id, buf, "");
            }
            None => {
                copy(ctx, buf.clone());
                buf.clear();
            }
        }
        ui.close_menu();
    }
    if ui.button("Copy").clicked() {
        copy(ctx, sel.map(|(a, b)| char_slice(buf, a, b)).unwrap_or_else(|| buf.clone()));
        ui.close_menu();
    }
    if ui.button("Select all").clicked() {
        if let Some(mut st) = egui::TextEdit::load_state(ctx, id) {
            let n = buf.chars().count();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
            st.store(ctx, id);
        }
        ui.close_menu();
    }
    if ui.button("Clear").clicked() {
        buf.clear();
        ui.close_menu();
    }
}

/// One horizontally scrolling row of small buttons (swipe sideways for more).
/// Claude-style thinking spark: the only animation in the chat. Redraws ~15 times a second while a job runs.
fn busy_dots(ui: &mut egui::Ui, color: Color32, saver: bool) {
    let t = ui.input(|i| i.time) as f32;
    spark(ui, 18.0, color, t * 1.6);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(if saver { 150 } else { 66 }));
}

/// Eight-ray spark (rays alternate long and short), rotated by `angle` radians.
pub fn spark(ui: &mut egui::Ui, size: f32, color: Color32, angle: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let c = rect.center();
    let r = size * 0.5;
    for k in 0..8 {
        let a = angle + k as f32 * std::f32::consts::TAU / 8.0;
        let len = if k % 2 == 0 { r } else { r * 0.62 };
        let d = egui::vec2(a.cos(), a.sin());
        ui.painter().line_segment([c + d * (r * 0.18), c + d * len], egui::Stroke::new((size * 0.11).max(1.2), color));
    }
}

/// Tighter rows so pop-up menus fit above the keyboard / gesture bar instead of spilling off screen.
fn compact_menu(ui: &mut egui::Ui) {
    let sp = ui.spacing_mut();
    sp.interact_size.y = 30.0;
    sp.button_padding = egui::vec2(10.0, 4.0);
    sp.item_spacing = egui::vec2(6.0, 2.0);
}

fn scroll_row(ui: &mut egui::Ui, id: &'static str, add: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::horizontal().id_salt(id).auto_shrink([false, true]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.horizontal(|ui| add(ui));
    });
}

/// Ask the app to open the Select & copy sheet for `text` (works from any render function).
pub fn req_select(ctx: &egui::Context, text: impl Into<String>) {
    let t: String = text.into();
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("kx_select_req"), t));
    ctx.request_repaint();
}

pub fn copy(ctx: &egui::Context, text: impl Into<String>) {
    let t: String = text.into();
    if !crate::android_perm::set_clipboard(&t) {
        ctx.copy_text(t);
    }
}

/// Writes a chat as Markdown into the output folder (falls back to the sandbox).
pub fn export_md(title: &str, id: &str, rows: &[(u8, String)]) -> Result<PathBuf, String> {
    let mut md = format!("# {title}\n\n_Exported from Kryptx v{VERSION}_\n\n");
    let mut in_steps = false;
    for (k, t) in rows {
        match Kind::from_code(*k) {
            Kind::User => {
                in_steps = false;
                md += &format!("\n**You:** {t}\n\n");
            }
            Kind::Tool => {
                md += &format!("- `{}`\n", t.trim_start_matches("● "));
                in_steps = true;
            }
            Kind::Result => md += &format!("  {}\n", t.trim()),
            Kind::Think | Kind::Banner | Kind::Info => {}
            _ => {
                if in_steps {
                    md.push('\n');
                    in_steps = false;
                }
                md += &format!("{t}\n");
            }
        }
    }
    let slug: String = title.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(24).collect();
    let name = format!("chat_{}_{}.md", slug, id.chars().take(6).collect::<String>());
    for dir in [config::export_dir(), config::sandbox_dir()] {
        let _ = std::fs::create_dir_all(&dir);
        if std::fs::write(dir.join(&name), &md).is_ok() {
            return Ok(dir.join(&name));
        }
    }
    Err("no writable folder".into())
}

/// Text box with a Paste button and a long-press Paste/Copy/Clear menu.
/// `rows <= 1` makes it single-line; `replace` overwrites instead of appending.
pub fn field(ui: &mut egui::Ui, buf: &mut String, hint: &str, password: bool, rows: usize, replace: bool) -> egui::Response {
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 74.0).max(60.0);
        let r = if rows <= 1 {
            ui.add(egui::TextEdit::singleline(buf).hint_text(hint).password(password).desired_width(w))
        } else {
            ui.add(egui::TextEdit::multiline(buf).hint_text(hint).desired_rows(rows).desired_width(w).font(FontId::monospace(13.0)))
        };
        let mut paste = ui.button("Paste").clicked();
        let rid = r.id;
        r.context_menu(|ui| edit_menu(ui, &ctx, rid, buf, &mut paste));
        if paste {
            if let Some(t) = crate::android_perm::clipboard_text() {
                let t = if rows <= 1 { t.trim().lines().next().unwrap_or("").to_string() } else { t };
                if replace || password {
                    *buf = t;
                } else {
                    insert_at_cursor(&ctx, rid, buf, &t);
                }
            }
        }
        r
    })
    .inner
}

/// Slash commands for TAB completion.
const SLASH_CMDS: &[&str] = &[
    "/home", "/chat", "/chats", "/files", "/outputs", "/compare", "/usage", "/prompts", "/tools", "/settings", "/terms", "/help", "/about", "/new", "/clear", "/stop", "/retry", "/find", "/export", "/open",
    "/fix", "/clean", "/html", "/offline", "/shot", "/projects", "/models", "/skills", "/skill", "/plan", "/macro", "/notes", "/note", "/audit", "/view", "/scripts", "/inbox", "/secrets", "/manifest", "/lstrings", "/full", "/device", "/trun", "/termux", "/attach", "/detach", "/attached", "/search", "/report", "/bundle", "/share", "/yolo", "/thinking", "/run", "/diff", "/endpoint", "/key", "/install",
];

#[derive(Clone, Copy)]
pub struct Pal {
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub accent: Color32,
    pub gold: Color32,
    pub cream: Color32,
    pub dim: Color32,
    pub red: Color32,
    pub green: Color32,
}

/// Red outline for the Black & Red theme (none for the other themes).
pub fn ol(p: Pal) -> egui::Stroke {
    if p.bg.r() > 128 { egui::Stroke::NONE } else { egui::Stroke::new(0.8_f32, dk(p.accent, 0.45)) }
}

/// The { ||| } logo, drawn (no font glyphs needed). Returns the used rect.
pub fn logo(ui: &mut egui::Ui, size: f32, p: Pal) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let pt = ui.painter();
    let u = size / 108.0;
    let at = |x: f32, y: f32| egui::pos2(rect.left() + x * u, rect.top() + y * u);
    pt.rect_filled(rect, Rounding::same(24.0 * u), Color32::from_rgb(5, 0, 0));
    pt.rect_stroke(rect.shrink(4.0 * u), Rounding::same(20.0 * u), egui::Stroke::new((1.4 * u).max(0.8), dk(p.accent, 0.6)));
    let red = egui::Stroke::new((4.5 * u).max(1.2), p.accent);
    for sgn in [-1.0_f32, 1.0] {
        let x = |dx: f32| 54.0 + sgn * dx;
        let pts = [at(x(18.0), 28.0), at(x(26.0), 31.0), at(x(27.0), 38.0), at(x(27.0), 46.0), at(x(31.0), 52.0), at(x(34.0), 54.0), at(x(31.0), 56.0), at(x(27.0), 62.0), at(x(27.0), 70.0), at(x(26.0), 77.0), at(x(18.0), 80.0)];
        pt.add(egui::Shape::line(pts.to_vec(), red));
    }
    for dx in [-8.0_f32, 0.0, 8.0] {
        pt.line_segment([at(54.0 + dx, 36.0), at(54.0 + dx, 72.0)], egui::Stroke::new((4.5 * u).max(1.2), Color32::from_rgb(0xF4, 0xEC, 0xEC)));
    }
    rect
}

/// Scale a colour's brightness (used to derive outline and fill shades from the accent).
pub fn dk(c: Color32, f: f32) -> Color32 {
    Color32::from_rgb((c.r() as f32 * f).min(255.0) as u8, (c.g() as f32 * f).min(255.0) as u8, (c.b() as f32 * f).min(255.0) as u8)
}

pub const ACCENTS: &[(&str, &str, [u8; 3])] = &[
    ("red", "Red", [0xFF, 0x2A, 0x2A]),
    ("orange", "Orange", [0xEF, 0x5C, 0x2C]),
    ("green", "Green", [0x2E, 0xD4, 0x7A]),
    ("blue", "Blue", [0x4D, 0xA3, 0xFF]),
    ("purple", "Purple", [0xB1, 0x6C, 0xFF]),
    ("pink", "Pink", [0xFF, 0x5F, 0xA2]),
    ("crimson", "Crimson", [0xD7, 0x1E, 0x3C]),
    ("blood", "Blood", [0xB3, 0x12, 0x12]),
    ("ember", "Ember", [0xFF, 0x4D, 0x2E]),
];

impl Pal {
    /// `accent` is "auto" (theme default) or one of `ACCENTS`.
    fn of(theme: &str, accent: &str) -> Pal {
        let pick = ACCENTS.iter().find(|a| a.0 == accent).map(|a| Color32::from_rgb(a.2[0], a.2[1], a.2[2]));
        if theme == "claude" {
            return Pal {
                bg: Color32::from_rgb(0xFA, 0xF9, 0xF5),
                panel: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                card: Color32::from_rgb(0xF0, 0xEE, 0xE6),
                accent: pick.map(|c| dk(c, 0.9)).unwrap_or(Color32::from_rgb(0xD9, 0x77, 0x57)),
                gold: Color32::from_rgb(0x8A, 0x5A, 0x1A),
                cream: Color32::from_rgb(0x1F, 0x1E, 0x1D),
                dim: Color32::from_rgb(0x73, 0x72, 0x6C),
                red: Color32::from_rgb(0xB5, 0x3A, 0x2E),
                green: Color32::from_rgb(0x2E, 0x7D, 0x4F),
            };
        }
        if theme == "claude-dark" {
            return Pal {
                bg: Color32::from_rgb(0x26, 0x26, 0x24),
                panel: Color32::from_rgb(0x1F, 0x1E, 0x1D),
                card: Color32::from_rgb(0x30, 0x30, 0x2E),
                accent: pick.unwrap_or(Color32::from_rgb(0xD9, 0x77, 0x57)),
                gold: Color32::from_rgb(0xE8, 0xB9, 0x6B),
                cream: Color32::from_rgb(0xEC, 0xE9, 0xE1),
                dim: Color32::from_rgb(0x9C, 0x9A, 0x92),
                red: Color32::from_rgb(0xE0, 0x6B, 0x5C),
                green: Color32::from_rgb(0x5C, 0xC0, 0x8A),
            };
        }
        if theme == "light" {
            return Pal {
                bg: Color32::from_rgb(0xF6, 0xF3, 0xF1),
                panel: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                card: Color32::from_rgb(0xEC, 0xE7, 0xE4),
                accent: pick.map(|c| dk(c, 0.85)).unwrap_or(Color32::from_rgb(0xD9, 0x48, 0x0F)),
                gold: Color32::from_rgb(0x9A, 0x62, 0x00),
                cream: Color32::from_rgb(0x1B, 0x1A, 0x19),
                dim: Color32::from_rgb(0x6B, 0x64, 0x5F),
                red: Color32::from_rgb(0xC6, 0x28, 0x28),
                green: Color32::from_rgb(0x1E, 0x8E, 0x3E),
            };
        }
        if theme == "redline" {
            return Pal {
                bg: Color32::BLACK,
                panel: Color32::from_rgb(0x07, 0x00, 0x00),
                card: Color32::from_rgb(0x0E, 0x02, 0x02),
                accent: pick.unwrap_or(Color32::from_rgb(0xFF, 0x2A, 0x2A)),
                gold: Color32::from_rgb(0xFF, 0x8A, 0x7A),
                cream: Color32::from_rgb(0xF4, 0xEC, 0xEC),
                dim: Color32::from_rgb(0x9A, 0x7A, 0x7A),
                red: Color32::from_rgb(0xFF, 0x4D, 0x4D),
                green: Color32::from_rgb(0x3D, 0xDC, 0x84),
            };
        }
        let (bg, panel, card) = if theme == "graphite" {
            (Color32::from_rgb(0x1E, 0x1F, 0x22), Color32::from_rgb(0x2B, 0x2D, 0x31), Color32::from_rgb(0x34, 0x37, 0x3C))
        } else {
            (Color32::from_rgb(0x0D, 0x0D, 0x0C), Color32::from_rgb(0x16, 0x16, 0x15), Color32::from_rgb(0x1F, 0x1F, 0x1D))
        };
        Pal {
            bg, panel, card,
            accent: pick.unwrap_or(Color32::from_rgb(0xEF, 0x5C, 0x2C)),
            gold: Color32::from_rgb(0xFF, 0xD0, 0x6B),
            cream: Color32::from_rgb(0xF8, 0xF8, 0xEC),
            dim: Color32::from_rgb(0x8E, 0x8E, 0x84),
            red: Color32::from_rgb(0xF0, 0x47, 0x47),
            green: Color32::from_rgb(0x3D, 0xDC, 0x84),
        }
    }
}

pub const HELP: &str = "Just type to talk to the AI agent - it reads the attached file, runs tools and answers.\n\
Pages:    /home /chat /chats /files /outputs /prompts /tools /settings /terms /help /about\n\
Chat:     /new  /clear  /stop  /retry  /find <text>  /export  /open <path|last>\n\
Files:    /attach <file|folder>  /detach  /attached  /search [--hex] <text>  /report [--run]  /bundle [--sandbox] [--copy]  /share\n\
Usage:    /usage (tokens, requests, limits)   Auto-try: Settings > Auto-try\n\
Modes:    /yolo [on|off]  /thinking [on|off]  (both ON by default; YOLO lets the AI run shell commands, install pure-Python packages and save results to Download/kryptx_out)
Termux:   /termux (open Termux + copy the path command)   /trun <cmd> (run inside Termux)   /device (phone info + diagnostics)   /fix (repair everything)   /skills /skill <name> (pin)   /plan (approve plan first)   /macro <name>   /view <file> (colour viewer)   /notes /note <text> /audit   /scripts /inbox   /secrets /manifest /lstrings /full /clean (tidy Lua) /html (report to HTML, print to PDF) /offline /shot (attach screenshot) /projects   Outputs > To Termux sends a text file
Select:   long-press any message > Select text... (drag, double-tap word, triple-tap line, COPY / ALL / SHARE)   Keys: ESC TAB CTRL arrows\n\
Analyse:  /run [secs] (hooked Lua 5.4: captures layers + API trace)  /diff (compare)  /inspect  /deobf  /decrypt [xor|rc4|xor-b64|rc4-b64 KEY]  /encrypt <xor|rc4> KEY\n\
          /strings [min]  /hex [offset len]  /elf  /apk  /beautify  /minify  /dex [filter]  /smali <class>  /termux  /patch <offset> <hex bytes>\n\
Output:   /save [name]   /copy\n\
AI:       /provider nvidia|groq|openrouter|openai|custom   /model <id>   /models (picker)\n\
          /endpoint <url>   /key <api key>   /install on|off\n\
App:      /update (check + open download page)   /zoom 1.2   /status   /privacy";

const CHIPS: &[(&str, &str)] = &[("Files", "/files"), ("Inspect", "/inspect"), ("Deobf", "/deobf"), ("Decrypt", "/decrypt"), ("Hex", "/hex"), ("Strings", "/strings"), ("Run", "/run"), ("New", "/new")];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page { Home, Chat, Chats, Files, Outputs, Compare, Usage, Prompts, Tools, Settings, Terms, Help, About, Notes, Scripts, Viewer, Skills, Projects }

impl Page {
    pub const ALL: [(Page, &'static str); 17] = [
        (Page::Home, "Home"), (Page::Chat, "Chat"), (Page::Chats, "Saved chats"), (Page::Files, "Files"),
        (Page::Outputs, "Outputs"), (Page::Compare, "Compare"), (Page::Usage, "Usage"), (Page::Prompts, "Prompts"), (Page::Tools, "Tools"), (Page::Settings, "Settings"),
        (Page::Projects, "Projects"), (Page::Skills, "Skills"), (Page::Notes, "Notes"), (Page::Scripts, "Termux"), (Page::Terms, "Terms & Privacy"), (Page::Help, "Help"), (Page::About, "About"),
    ];
    pub fn title(self) -> &'static str {
        if self == Page::Viewer {
            return "Viewer";
        }
        Self::ALL.iter().find(|(p, _)| *p == self).map(|(_, t)| *t).unwrap_or("Kryptx")
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { User, Text, Tool, Result, Out, Info, Error, Banner, Think }

impl Kind {
    fn code(self) -> u8 {
        match self { Kind::User => 0, Kind::Text => 1, Kind::Tool => 2, Kind::Result => 3, Kind::Out => 4, Kind::Info => 5, Kind::Error => 6, Kind::Banner => 7, Kind::Think => 8 }
    }
    fn from_code(c: u8) -> Kind {
        match c { 0 => Kind::User, 2 => Kind::Tool, 3 => Kind::Result, 4 => Kind::Out, 5 => Kind::Info, 6 => Kind::Error, 7 => Kind::Banner, 8 => Kind::Think, _ => Kind::Text }
    }
}

pub struct Line { pub kind: Kind, pub text: String }

enum Msg {
    Chunk(u64, String),
    Local(u64, String),
    Done(u64, Option<String>),
    Release(Result<net::Release, String>, bool),
    Upd(extras::UpdEvt),
    SkillImport(Result<(String, String), String>),
    Models(Result<Vec<String>, String>),
    TermuxTest(Result<String, String>),
}

pub struct KryptxApp {
    pub(crate) cfg: Config,
    saved_cfg: Config,
    pub(crate) pal: Pal,
    pub(crate) page: Page,
    pub(crate) drawer: bool,
    // chat
    pub(crate) lines: Vec<Line>,
    partial: String,
    pub(crate) input: String,
    pub(crate) busy: bool,
    gen: u64,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub(crate) file: Option<PathBuf>,
    /// more attached files (multi-file chats)
    pub(crate) extra: Vec<PathBuf>,
    ctrl: bool,
    undo: String,
    transcript: String,
    pub(crate) last_written: Option<PathBuf>,
    pub(crate) chat_id: String,
    pub(crate) x: extras::Extras,
    chat_title: String,
    input_focused: bool,
    // files
    pub(crate) dir: PathBuf,
    pub(crate) path_edit: String,
    pub(crate) fsearch: String,
    pub(crate) only_interesting: bool,
    pub(crate) all_files: bool,
    // updates / models
    pub(crate) release: Option<net::Release>,
    pub(crate) update_msg: String,
    pub(crate) checking: bool,
    pub(crate) models: Vec<String>,
    pub(crate) model_msg: String,
    pub(crate) model_filter: String,
    // tools page
    pub(crate) t_op: usize,
    pub(crate) t_in: String,
    pub(crate) t_key: String,
    pub(crate) t_hex: bool,
    pub(crate) t_out: String,
    // prompts page
    pub(crate) p_title: String,
    pub(crate) p_body: String,
    // legal page
    pub(crate) legal_tab: usize,
    // measured insets in points: top, bottom, keyboard
    pub(crate) inset: (f32, f32, f32),
    base_h: f32,
    run_mark: usize,
    live: String,
    live_think: String,
    run_start: Option<std::time::Instant>,
    last_prompt: String,
    in_fence: bool,
    search_open: bool,
    pub(crate) search: String,
    pub(crate) cmp_a: String,
    pub(crate) cmp_b: String,
    pub(crate) cmp_rows: Vec<(Option<crate::diff::Op>, String)>,
    pub(crate) cmp_msg: String,
    // usage + limits
    pub(crate) usage: crate::usage::Usage,
    warned: u8,
    warned_day: String,
    pub(crate) override_day: String,
    // auto-try
    last_activity: std::time::Instant,
    user_stopped: bool,
    auto_left: u32,
    steps_left: u32,
    auto_at: Option<(std::time::Instant, String)>,
    // app lock, backup
    locked: bool,
    pub(crate) sel_text: Option<String>,
    keys_open: bool,
    last_frame: std::time::Instant,
    next_check: std::time::Instant,
    pub(crate) integ_warn: String,
    pub(crate) integ_report: std::sync::Arc<std::sync::Mutex<String>>,
    pub(crate) pin_entry: String,
    pub(crate) pin_err: String,
    pub(crate) pin_fail: u32,
    pub(crate) pin_until: Option<std::time::Instant>,
    pub(crate) pin_a: String,
    pub(crate) pin_b: String,
    pub(crate) pin_msg: String,
    pub(crate) bk_secrets: bool,
    pub(crate) bk_msg: String,
    auto_run: bool,
    // termux-like selection + history
    pub(crate) sel_mode: bool,
    sel_a: Option<usize>,
    sel_b: Option<usize>,
    hist: Vec<String>,
    hist_i: Option<usize>,
}

fn classify(l: &str) -> Kind {
    if l.starts_with("~ ") {
        Kind::Think
    } else if l.starts_with("● ") {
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

fn default_prompts() -> Vec<(String, String)> {
    [
        ("Decrypt this Lua", "Decrypt and deobfuscate the attached Lua file. Peel every loadstring layer, identify the obfuscator, and show the final readable source."),
        ("Identify obfuscator", "Which obfuscator or packer produced the attached file? Give the evidence and the best way to unpack it."),
        ("Explain this APK", "Analyse the attached APK: permissions, components, native libraries, URLs and secrets. What does it do and what looks risky?"),
        ("Audit native library", "Inspect the attached ELF .so: hardening flags, JNI exports, imports and interesting strings. Summarise the findings."),
        ("Find hidden strings", "Find encoded or encrypted strings in the attached file, decode what you can and list URLs, keys and endpoints."),
    ]
    .iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect()
}

impl KryptxApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut cfg = Config::load();
        if cfg.prompts.is_empty() {
            cfg.prompts = default_prompts();
        }
        if cfg.theme_v < 2 {
            // v1.5.x: the Black & Red theme becomes the default for existing installs once
            cfg.theme = "redline".into();
            cfg.theme_v = 2;
        }
        cc.egui_ctx.set_zoom_factor(cfg.zoom);
        let (tx, rx) = channel();
        let start = if cfg!(target_os = "android") {
            PathBuf::from("/sdcard/Download")
        } else {
            std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|h| PathBuf::from(h).join("Downloads")).filter(|p| p.is_dir()).unwrap_or_else(|| PathBuf::from("."))
        };
        let pal = Pal::of(&cfg.theme, &cfg.accent);
        let locked0 = !cfg.pin_hash.is_empty();
        let auto_update = cfg.auto_update && !cfg.repo.is_empty();
        let mut app = Self {
            saved_cfg: cfg.clone(), cfg, pal, page: Page::Home, drawer: false, lines: vec![], partial: String::new(), input: String::new(),
            busy: false, gen: 0, tx, rx, file: None, extra: Vec::new(), ctrl: false, undo: String::new(), transcript: String::new(), last_written: None, chat_id: String::new(), x: Default::default(), chat_title: String::new(),
            input_focused: false, path_edit: start.display().to_string(), dir: start, fsearch: String::new(), only_interesting: true,
            all_files: crate::android_perm::has_all_files_access(), release: None, update_msg: String::new(), checking: false, models: vec![],
            model_msg: String::new(), model_filter: String::new(), t_op: 0, t_in: String::new(), t_key: String::new(), t_hex: false,
            t_out: String::new(), p_title: String::new(), p_body: String::new(), legal_tab: 0, inset: (28.0, 16.0, 0.0), base_h: 0.0, run_mark: 0, live: String::new(), live_think: String::new(), run_start: None, last_prompt: String::new(), in_fence: false, search_open: false, search: String::new(),
            cmp_a: String::new(), cmp_b: String::new(), cmp_rows: vec![], cmp_msg: String::new(),
            usage: crate::usage::Usage::load(), warned: 0, warned_day: String::new(), override_day: String::new(),
            last_activity: std::time::Instant::now(), user_stopped: false, auto_left: 0, steps_left: 0, auto_at: None, auto_run: false, locked: locked0, sel_text: None, keys_open: true, last_frame: std::time::Instant::now(), next_check: std::time::Instant::now() + std::time::Duration::from_secs(6 * 3600), integ_warn: String::new(), integ_report: Default::default(), pin_entry: String::new(), pin_err: String::new(), pin_fail: 0, pin_until: None, pin_a: String::new(), pin_b: String::new(), pin_msg: String::new(), bk_secrets: false, bk_msg: String::new(),
            sel_mode: false, sel_a: None, sel_b: None, hist: vec![], hist_i: None,
        };
        let cur = app.cfg.current_chat.clone();
        if cur.is_empty() || !app.load_chat(&cur) {
            app.new_chat();
        }
        app.startup_integrity();
        app.cleanup_updates();
        if auto_update {
            app.check_update(&cc.egui_ctx, false);
        }
        if app.cfg.run_pending {
            app.cfg.run_pending = false;
            let key_ok = !app.cfg.api_key.is_empty() || app.cfg.provider == "custom";
            if app.cfg.auto_resume && key_ok && app.lines.iter().any(|l| l.kind == Kind::User) {
                app.push(Kind::Info, "~ the app was closed or went to sleep during a run - resuming automatically");
                app.auto_left = app.cfg.auto_tries;
                app.steps_left = app.cfg.auto_steps_times;
                app.auto_run = true;
                app.ask_ai(&cc.egui_ctx, "Continue where you stopped (the app was closed or went to sleep). Finish the task and give the final answer.".to_string());
            }
        }
        app
    }

    // ---------- chat state ----------

    fn banner(&mut self) {
        self.push(Kind::Banner, &format!("{{ ||| }}  Kryptx v{VERSION}"));
        self.push(Kind::Info, "AI terminal for Lua deobfuscation & reverse engineering (Lua, APK, DEX, ELF, any file)");
        self.push(Kind::Info, "Open ☰ > Files to attach a file, then just ask. /help lists commands.");
        let mode = format!("mode: yolo {} · thinking {}   (toggle with /yolo and /thinking)", if self.cfg.yolo { "ON" } else { "off" }, if self.cfg.thinking { "ON" } else { "off" });
        self.push(Kind::Info, &mode);
    }

    /// Classify a streamed line; inside ``` fences everything is plain text (code keeps its indentation).
    fn classify_line(&mut self, l: &str) -> Kind {
        if l.trim_start().starts_with("```") {
            self.in_fence = !self.in_fence;
            return Kind::Text;
        }
        if self.in_fence {
            Kind::Text
        } else {
            classify(l)
        }
    }

    pub(crate) fn push(&mut self, kind: Kind, text: &str) {
        self.lines.push(Line { kind, text: text.to_string() });
        if self.lines.len() > 4000 {
            self.lines.drain(..1000);
        }
    }

    pub(crate) fn new_chat(&mut self) {
        if self.busy {
            self.stop();
        }
        self.persist();
        self.chat_id = chats::new_id();
        self.chat_title.clear();
        self.lines.clear();
        self.partial.clear();
        self.transcript.clear();
        self.cfg.current_chat = self.chat_id.clone();
        self.banner();
    }

    pub(crate) fn load_chat(&mut self, id: &str) -> bool {
        match chats::load(id) {
            Some(c) => {
                if self.busy {
                    self.stop();
                }
                self.persist();
                self.chat_id = c.id;
                self.chat_title = c.title;
                self.lines = c.lines.into_iter().map(|l| Line { kind: Kind::from_code(l.k), text: l.t }).collect();
                self.partial.clear();
                self.cfg.current_chat = self.chat_id.clone();
                true
            }
            None => false,
        }
    }

    /// Save the current chat if the user wrote anything in it.
    pub(crate) fn persist(&mut self) {
        if self.chat_id.is_empty() || !self.lines.iter().any(|l| l.kind == Kind::User) {
            return;
        }
        let lines = self.lines.iter().map(|l| chats::SavedLine { k: l.kind.code(), t: l.text.clone() }).collect();
        chats::save(&chats::Chat { id: self.chat_id.clone(), title: self.chat_title.clone(), updated: chats::now(), lines });
    }

    pub(crate) fn stop(&mut self) {
        if self.auto_at.take().is_some() {
            self.user_stopped = true;
            self.push(Kind::Error, "! auto-try cancelled");
            if !self.busy {
                return;
            }
        }
        if !self.busy {
            return;
        }
        self.user_stopped = true;
        self.cfg.run_pending = false;
        ai_bridge::cancel();
        self.gen += 1; // late output from the old run is ignored
        self.busy = false;
        self.partial.clear();
        self.live.clear();
        self.live_think.clear();
        self.run_start = None;
        self.in_fence = false;
        self.push(Kind::Error, "! stopped");
        self.persist();
    }

    fn pump(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Chunk(g, s) if g == self.gen => {
                    self.last_activity = std::time::Instant::now();
                    if let Some(rest) = s.strip_prefix('\u{5}') {
                        let mut it = rest.trim_end_matches(['\u{3}', '\n', '\r']).split_whitespace();
                        let tin: u64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                        let tout: u64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                        self.record_usage(tin, tout, 1, 0);
                        continue;
                    }
                    if s.starts_with('\u{1}') || s.starts_with('\u{2}') {
                        // live preview frame from the HTTP stream
                        let body = s[1..].trim_end_matches('\u{3}');
                        let (buf, other) = if s.starts_with('\u{1}') { (&mut self.live, false) } else { (&mut self.live_think, true) };
                        buf.push_str(body);
                        let keep = if other { 400 } else { 800 };
                        if buf.chars().count() > keep * 2 {
                            let cut: String = buf.chars().rev().take(keep).collect::<Vec<_>>().into_iter().rev().collect();
                            *buf = cut;
                        }
                        ctx.request_repaint();
                        continue;
                    }
                    self.live.clear();
                    self.live_think.clear();
                    self.transcript.push_str(&s);
                    self.partial.push_str(&s);
                    while let Some(i) = self.partial.find('\n') {
                        let line: String = self.partial.drain(..=i).collect();
                        let line = line.trim_end_matches(['\n', '\r']).to_string();
                        let k = self.classify_line(&line);
                        self.push(k, &line);
                    }
                }
                Msg::Local(g, s) if g == self.gen => {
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
                    self.persist();
                }
                Msg::Done(g, err) if g == self.gen => {
                    self.live.clear();
                    self.live_think.clear();
                    if !self.partial.is_empty() {
                        let p = std::mem::take(&mut self.partial);
                        let k = self.classify_line(&p);
                        self.push(k, p.trim_end());
                    }
                    if let Some(e) = err {
                        self.push(Kind::Error, &format!("! {e}"));
                    } else if self.lines.len() <= self.run_mark {
                        self.push(Kind::Error, "! The AI returned nothing. Check API key, model and endpoint in Settings > AI > Test connection.");
                    }
                    self.busy = false;
                    self.in_fence = false;
                    self.x.out_files = Self::new_outputs(self.x.run_t0.take());
                    if let Some(t0) = self.run_start.take() {
                        let toks = self.transcript.chars().count() / 4;
                        if self.x.tok_chat != self.chat_id {
                            self.x.tok_chat = self.chat_id.clone();
                            self.x.tok_total = 0;
                        }
                        self.x.tok_total += toks as u64;
                        self.push(Kind::Info, &format!("· {:.1}s · ≈{} tokens · chat total ≈{}", t0.elapsed().as_secs_f32(), toks, self.x.tok_total));
                        self.record_usage(0, 0, 0, t0.elapsed().as_secs());
                    }
                    self.cfg.run_pending = false;
                    self.persist();
                    self.after_run();
                }
                Msg::TermuxTest(r) => {
                    self.x.tx_busy = false;
                    self.x.tx_msg = match r {
                        Ok(t) => format!("Termux answered:\n{}", t.trim()),
                        Err(e) => format!("! {e}"),
                    };
                }
                Msg::Upd(e) => self.on_upd(ctx, e),
                Msg::SkillImport(r) => self.on_skill_import(r),
                Msg::Release(r, manual) => {
                    self.checking = false;
                    match r {
                        Ok(rel) => {
                            if net::is_newer(&rel.tag, VERSION) {
                                self.update_msg = format!("Update available: {} (you have v{VERSION})", rel.tag);
                                if self.cfg.notify && self.cfg.notified_tag != rel.tag {
                                    self.cfg.notified_tag = rel.tag.clone();
                                    crate::android_perm::notify("Kryptx update available", &format!("{} is out (you have v{VERSION}). Open Kryptx > Settings > Update.", rel.tag));
                                    self.persist();
                                }
                                self.release = Some(rel);
                                if self.cfg.auto_download && !self.x.upd_busy && self.x.upd_path.is_none() && crate::android_perm::can_install_packages() {
                                    self.start_update(ctx, false);
                                }
                            } else {
                                self.release = None;
                                self.update_msg = format!("You are up to date (v{VERSION}).");
                            }
                        }
                        Err(e) => self.update_msg = if manual { format!("Update check failed: {e}") } else { String::new() },
                    }
                }
                Msg::Models(r) => match r {
                    Ok(v) => {
                        self.model_msg = format!("{} models", v.len());
                        self.models = v;
                    }
                    Err(e) => self.model_msg = format!("Could not load models: {e}"),
                },
                _ => {} // stale output from a stopped run
            }
            ctx.request_repaint();
        }
    }

    /// Text of the latest AI answer block.
    pub(crate) fn last_answer(&self) -> String {
        let mut j = self.lines.len();
        while j > 0 && self.lines[j - 1].kind != Kind::Text {
            j -= 1;
        }
        let end = j;
        while j > 0 && self.lines[j - 1].kind == Kind::Text {
            j -= 1;
        }
        self.lines[j..end].iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n").trim().to_string()
    }

    pub(crate) fn share(&mut self, text: &str) {
        if text.trim().is_empty() {
            self.push(Kind::Error, "! nothing to share yet");
        } else if !crate::android_perm::share_text("Kryptx", text) {
            self.push(Kind::Error, "! could not open the share sheet");
        } else if text.chars().count() > 90_000 {
            self.push(Kind::Info, "shared the first 90,000 characters (Android size limit)");
        }
    }

    pub(crate) fn retry_last(&mut self, ctx: &egui::Context) {
        if self.busy || self.last_prompt.is_empty() {
            return;
        }
        let p = self.last_prompt.clone();
        self.auto_left = self.cfg.auto_tries;
        self.steps_left = self.cfg.auto_steps_times;
        self.push(Kind::User, &p);
        self.ask_ai(ctx, p);
    }

    pub(crate) fn export_current(&mut self) {
        let rows: Vec<(u8, String)> = self.lines.iter().map(|l| (l.kind.code(), l.text.clone())).collect();
        let title = if self.chat_title.is_empty() { "chat".to_string() } else { self.chat_title.clone() };
        match export_md(&title, &self.chat_id, &rows) {
            Ok(p) => self.push(Kind::Info, &format!("exported {}", p.display())),
            Err(e) => self.push(Kind::Error, &format!("! export failed: {e}")),
        }
    }

    // ---------- usage, limits, auto-try ----------

    pub(crate) fn record_usage(&mut self, tin: u64, tout: u64, reqs: u32, secs: u64) {
        let day = crate::usage::today();
        self.usage.add(&day, &self.chat_id, tin, tout, reqs, secs);
        self.usage.save();
        if tin + tout > 0 && self.check_limits(true) {
            ai_bridge::cancel();
            self.gen += 1;
            self.busy = false;
            self.user_stopped = true;
            self.partial.clear();
            self.live.clear();
            self.live_think.clear();
            self.run_start = None;
            self.cfg.run_pending = false;
            self.push(Kind::Error, "! usage limit reached - stopped. Open ☰ > Usage to raise the limit or allow it for today.");
            self.persist();
        }
    }

    /// Active limits as (label, used, limit).
    pub(crate) fn limits(&self) -> Vec<(&'static str, u64, u64)> {
        let today = crate::usage::today();
        let d = self.usage.day(&today);
        let month = self.usage.sum(&today[..7]);
        let mut v = Vec::new();
        if self.cfg.lim_day_tokens > 0 {
            v.push(("daily tokens", d.tokens(), self.cfg.lim_day_tokens));
        }
        if self.cfg.lim_day_reqs > 0 {
            v.push(("daily requests", d.reqs as u64, self.cfg.lim_day_reqs as u64));
        }
        if self.cfg.lim_month_tokens > 0 {
            v.push(("monthly tokens", month.tokens(), self.cfg.lim_month_tokens));
        }
        if self.cfg.lim_chat_tokens > 0 {
            v.push(("this chat's tokens", self.usage.chat_tokens(&self.chat_id), self.cfg.lim_chat_tokens));
        }
        v
    }

    /// Warns at 80%. Returns true when a limit is exceeded and not overridden for today.
    fn check_limits(&mut self, _running: bool) -> bool {
        let today = crate::usage::today();
        if self.warned_day != today {
            self.warned_day = today.clone();
            self.warned = 0;
        }
        let mut blocked = false;
        for (i, (label, used, lim)) in self.limits().into_iter().enumerate() {
            if used >= lim {
                if self.override_day != today {
                    blocked = true;
                }
            } else if used * 10 >= lim * 8 && self.warned & (1 << i) == 0 {
                self.warned |= 1 << i;
                self.push(Kind::Error, &format!("! warning: {label} at {}% ({} of {})", used * 100 / lim, crate::usage::human(used), crate::usage::human(lim)));
            }
        }
        blocked
    }

    fn limit_blocked(&mut self) -> bool {
        if self.check_limits(false) {
            self.push(Kind::Error, "! usage limit reached - not sent. Open ☰ > Usage to raise the limit or tap 'Allow anyway for today'.");
            self.page = Page::Chat;
            return true;
        }
        false
    }

    /// Called when a run ends: decides whether to try again or continue automatically.
    fn after_run(&mut self) {
        if !self.cfg.auto_try || self.user_stopped {
            return;
        }
        let start = self.run_mark.min(self.lines.len());
        let new_lines: Vec<&Line> = self.lines[start..].iter().collect();
        let progress = new_lines.iter().any(|l| l.kind == Kind::Tool);
        let step_limit = new_lines.iter().any(|l| l.text.contains("step limit reached"));
        let errs: Vec<&str> = new_lines.iter().filter(|l| l.kind == Kind::Error && l.text.starts_with("! ") && !l.text.starts_with("! stopped")).map(|l| l.text.as_str()).collect();
        let fatal = errs.iter().any(|e| ["HTTP 400", "HTTP 401", "HTTP 403", "HTTP 404", "No API key", "usage limit"].iter().any(|k| e.contains(k)));
        let reason = errs.last().map(|e| crate::util::short(e.trim_start_matches("! "), 70));
        let base = self.last_prompt.clone();
        if let (Some(reason), false) = (reason, fatal) {
            let prompt = if progress {
                format!("Continue the task from where you stopped (the last attempt failed). Original request: {base}")
            } else {
                base
            };
            self.schedule_auto(prompt, &reason, false);
        } else if step_limit && !fatal && self.steps_left > 0 {
            self.steps_left -= 1;
            let n = self.cfg.auto_steps_times - self.steps_left;
            self.push(Kind::Info, &format!("~ step limit reached - continuing automatically ({n}/{})", self.cfg.auto_steps_times));
            self.auto_at = Some((std::time::Instant::now() + std::time::Duration::from_secs(1), "Continue the task from where you stopped and finish it. Give the final answer.".to_string()));
        }
    }

    fn schedule_auto(&mut self, prompt: String, reason: &str, _step: bool) {
        if self.auto_left == 0 {
            self.push(Kind::Error, "! auto-try gave up. Press Retry to try again, or check Settings > Auto-try.");
            return;
        }
        let attempt = self.cfg.auto_tries.saturating_sub(self.auto_left);
        let delay = (self.cfg.auto_pause.max(1) as u64 * (1u64 << attempt.min(5))).min(120);
        self.auto_left -= 1;
        self.push(Kind::Info, &format!("~ auto-try {}/{} in {delay}s ({reason}). Stop cancels.", attempt + 1, self.cfg.auto_tries));
        self.auto_at = Some((std::time::Instant::now() + std::time::Duration::from_secs(delay), prompt));
    }

    /// No output for too long: the connection probably died while the app slept.
    fn watchdog(&mut self, ctx: &egui::Context) {
        if self.busy {
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
            let limit = self.cfg.timeout_secs as u64 + 60;
            if self.last_activity.elapsed().as_secs() > limit {
                let secs = self.last_activity.elapsed().as_secs();
                ai_bridge::cancel();
                self.gen += 1;
                self.busy = false;
                self.partial.clear();
                self.live.clear();
                self.live_think.clear();
                self.run_start = None;
                self.in_fence = false;
                self.push(Kind::Error, &format!("! no response for {secs}s - the connection probably dropped"));
                self.persist();
                if self.cfg.auto_try && !self.user_stopped {
                    let base = self.last_prompt.clone();
                    self.schedule_auto(base, "no response", false);
                }
            }
        }
        if let Some((t, _)) = &self.auto_at {
            if !self.busy {
                if std::time::Instant::now() >= *t {
                    if let Some((_, p)) = self.auto_at.take() {
                        self.auto_run = true;
                        self.ask_ai(ctx, p);
                    }
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(500));
                }
            }
        }
    }

    // ---------- background jobs ----------

    pub(crate) fn check_update(&mut self, ctx: &egui::Context, manual: bool) {
        if self.checking {
            return;
        }
        self.checking = true;
        if manual {
            self.update_msg = "Checking…".into();
        }
        let (repo, tx, ctx) = (self.cfg.repo.clone(), self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Release(net::latest_release(&repo), manual));
            ctx.request_repaint();
        });
    }

    pub(crate) fn fetch_models(&mut self, ctx: &egui::Context) {
        self.model_msg = "Loading…".into();
        let (ep, key, tx, ctx) = (self.cfg.endpoint.clone(), self.cfg.api_key.clone(), self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Models(net::list_models(&ep, &key)));
            ctx.request_repaint();
        });
    }

    pub(crate) fn open_download(&mut self) {
        let url = match &self.release {
            Some(r) => r.page.clone(),
            None => format!("https://github.com/{}/releases", self.cfg.repo),
        };
        if !crate::android_perm::open_url(&url) {
            self.push(Kind::Error, &format!("! could not open a browser. Download page: {url}"));
        }
    }

    pub(crate) fn open_file(&mut self, p: PathBuf) {
        if p.is_dir() {
            self.path_edit = p.display().to_string();
            self.dir = p;
            self.page = Page::Files;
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
                let mut p = p;
                if self.cfg.sandbox_copy && size < 300 << 20 && !p.starts_with(config::sandbox_dir()) {
                    let dir = config::sandbox_dir().join("inputs");
                    let _ = std::fs::create_dir_all(&dir);
                    let dest = dir.join(p.file_name().unwrap_or_default());
                    if std::fs::copy(&p, &dest).is_ok() {
                        self.push(Kind::Info, &format!("copied into app sandbox: {}", dest.display()));
                        p = dest;
                    }
                }
                let s = p.display().to_string();
                self.cfg.recent.retain(|r| r != &s);
                self.cfg.recent.insert(0, s);
                self.cfg.recent.truncate(8);
                self.file = Some(p);
                self.extra.clear();
                self.page = Page::Chat;
            }
            Err(e) => {
                self.push(Kind::Error, &format!("! cannot open {}: {e}", p.display()));
                self.page = Page::Chat;
            }
        }
    }

    /// All attached files (primary first).
    pub(crate) fn attached(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.file.iter().cloned().collect();
        v.extend(self.extra.iter().cloned());
        v
    }

    /// Add a file to the chat without replacing the current ones (multi-file chats).
    pub(crate) fn add_file(&mut self, p: PathBuf) {
        if self.attached().len() >= 40 {
            self.push(Kind::Error, "! at most 40 files per chat");
            return;
        }
        let mut p = p;
        if self.cfg.sandbox_copy && !p.starts_with(config::sandbox_dir()) && std::fs::metadata(&p).map(|m| m.len() < 300 << 20).unwrap_or(false) {
            let dir = config::sandbox_dir().join("inputs");
            let _ = std::fs::create_dir_all(&dir);
            let dest = dir.join(p.file_name().unwrap_or_default());
            if std::fs::copy(&p, &dest).is_ok() {
                p = dest;
            }
        }
        if self.attached().contains(&p) {
            return;
        }
        if self.file.is_none() {
            self.file = Some(p.clone());
        } else {
            self.extra.push(p.clone());
        }
        let n = self.attached().len();
        self.push(Kind::Info, &format!("added {} ({n} file(s) attached)", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    }

    /// Attach every interesting file of a folder (APK, Lua, DEX, .so, zip, text) - up to 40.
    pub(crate) fn attach_folder(&mut self, dir: &Path) {
        let mut n = 0;
        match tools::list_dir(dir) {
            Ok(list) => {
                for e in list.into_iter().filter(|e| !e.is_dir && matches!(e.badge, "APK" | "LUA" | "DEX" | "SO" | "ZIP")).take(40) {
                    self.add_file(e.path);
                    n += 1;
                }
            }
            Err(e) => self.push(Kind::Error, &format!("! {e}")),
        }
        if n == 0 {
            self.push(Kind::Error, "! no APK/Lua/DEX/SO/ZIP files in that folder");
        }
        self.page = Page::Chat;
    }

    pub(crate) fn detach_all(&mut self) {
        self.file = None;
        self.extra.clear();
        self.push(Kind::Info, "all files detached");
    }

    pub(crate) fn run_local_pub(&mut self, ctx: &egui::Context, args: Vec<String>) {
        self.run_local(ctx, args);
    }

    fn run_local_many(&mut self, ctx: &egui::Context, jobs: Vec<Vec<String>>) {
        crate::python_rt::CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
        self.busy = true;
        let (tx, ctx, g) = (self.tx.clone(), ctx.clone(), self.gen);
        std::thread::spawn(move || {
            let out = jobs.iter().map(|a| cli::exec_args(a)).collect::<Vec<_>>().join("\n");
            let _ = tx.send(Msg::Local(g, out));
            ctx.request_repaint();
        });
    }

    fn run_local(&mut self, ctx: &egui::Context, args: Vec<String>) {
        crate::python_rt::CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
        self.busy = true;
        let (tx, ctx, g) = (self.tx.clone(), ctx.clone(), self.gen);
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Local(g, cli::exec_args(&args)));
            ctx.request_repaint();
        });
    }

    pub(crate) fn ask_ai(&mut self, ctx: &egui::Context, prompt: String) {
        if self.cfg.offline {
            match self.file.clone() {
                Some(f) => {
                    self.push(Kind::Info, "Offline mode: running the built-in full pipeline instead of the AI. (/offline turns this off)");
                    self.run_local(ctx, vec!["full".into(), f.display().to_string()]);
                }
                None => self.push(Kind::Error, "! Offline mode is on and no file is attached. Attach a file, or use /offline to go back to the AI."),
            }
            return;
        }
        if self.cfg.api_key.is_empty() && !matches!(self.cfg.provider.as_str(), "custom" | "ollama" | "lmstudio" | "llamacpp") {
            self.push(Kind::Error, "! No API key. Open ☰ > Settings (or /key <key>, or /provider custom for a local server).");
            return;
        }
        if self.limit_blocked() {
            return;
        }
        if self.chat_title.is_empty() {
            self.chat_title = crate::util::short(prompt.lines().next().unwrap_or("Chat"), 40);
        }
        self.busy = true;
        self.user_stopped = false;
        self.cfg.run_pending = true;
        self.last_activity = std::time::Instant::now();
        self.transcript.clear();
        self.run_mark = self.lines.len();
        self.run_start = Some(std::time::Instant::now());
        self.x.run_t0 = Some(std::time::SystemTime::now());
        self.x.out_files.clear();
        self.x.ws_label = if config::workspace_dir(&self.cfg.workspace) == config::work_dir() { "Kryptx_out".into() } else { String::new() };
        if !self.auto_run {
            self.last_prompt = prompt.clone();
        }
        self.auto_run = false;
        self.live.clear();
        self.live_think.clear();
        self.in_fence = false;
        self.page = Page::Chat;
        let session = chats::session_path(&self.chat_id);
        let prompt = self.project_prompt(prompt);
        let mut file: Vec<PathBuf> = self.file.iter().cloned().collect();
        file.extend(self.extra.iter().cloned());
        let (cfg, tx, ctx, g) = (self.cfg.clone(), self.tx.clone(), ctx.clone(), self.gen);
        std::thread::spawn(move || {
            let (t2, c2) = (tx.clone(), ctx.clone());
            let last = std::sync::Mutex::new(std::time::Instant::now() - std::time::Duration::from_secs(1));
            let r = ai_bridge::run_agent(&cfg, &prompt, &file, &session, move |chunk| {
                let _ = t2.send(Msg::Chunk(g, chunk));
                // streaming repaints are limited to ~12 per second: smooth enough, much easier on the battery
                let due = match last.lock() {
                    Ok(mut l) if l.elapsed() >= std::time::Duration::from_millis(80) => {
                        *l = std::time::Instant::now();
                        true
                    }
                    _ => false,
                };
                if due {
                    c2.request_repaint();
                } else {
                    c2.request_repaint_after(std::time::Duration::from_millis(80));
                }
            });
            if cfg.notify && crate::android_perm::in_background() {
                crate::android_perm::notify("Kryptx", if r.is_ok() { "The AI finished your request." } else { "The AI run stopped with an error." });
            }
            let _ = tx.send(Msg::Done(g, r.err()));
            ctx.request_repaint();
        });
    }

    pub(crate) fn submit(&mut self, ctx: &egui::Context) {
        let text = self.input.trim().to_string();
        match text.as_str() {
            "/stop" if self.busy => {
                self.input.clear();
                self.stop();
                return;
            }
            _ => {}
        }
        if text.is_empty() || self.busy {
            return;
        }
        self.input.clear();
        self.page = Page::Chat;
        self.auto_left = self.cfg.auto_tries;
        self.steps_left = self.cfg.auto_steps_times;
        if self.hist.last() != Some(&text) {
            self.hist.push(text.clone());
            if self.hist.len() > 60 {
                self.hist.remove(0);
            }
        }
        self.hist_i = None;
        if text != "/retry" {
            self.push(Kind::User, &text);
        }
        match text.strip_prefix('/') {
            Some(cmd) => self.slash(ctx, cmd),
            None => self.ask_ai(ctx, text),
        }
    }

    fn need_file(&mut self) -> Option<String> {
        match &self.file {
            Some(f) => Some(f.display().to_string()),
            None => {
                self.push(Kind::Error, "! No file attached. Use /open <path> or the Files page.");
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
            "home" => self.page = Page::Home,
            "chat" => self.page = Page::Chat,
            "chats" => self.page = Page::Chats,
            "files" | "f" => self.page = Page::Files,
            "outputs" => self.page = Page::Outputs,
            "compare" => self.page = Page::Compare,
            "attach" => match rest.first() {
                Some(_) => {
                    let mut pb = PathBuf::from(rest.join(" ").trim().to_string());
                    if !pb.is_absolute() { pb = self.dir.join(&pb); }
                    if pb.is_dir() { self.attach_folder(&pb); } else if pb.is_file() { self.add_file(pb); } else { self.push(Kind::Error, "! not found"); }
                }
                None => self.push(Kind::Error, "! usage: /attach <file or folder>  (adds to the chat)"),
            },
            "detach" => self.detach_all(),
            "attached" => {
                let l = self.attached();
                if l.is_empty() { self.push(Kind::Info, "no files attached"); }
                for f in l { self.push(Kind::Info, &format!("  {}", f.display())); }
            }
            "search" | "grep" => {
                let hex = rest.first() == Some(&"--hex");
                let words: Vec<&str> = if hex { rest[1..].to_vec() } else { rest.to_vec() };
                if words.is_empty() {
                    self.push(Kind::Error, "! usage: /search [--hex] <text>   (searches attached files, or the current folder)");
                } else {
                    let mut a = vec![s("search"), words.join(" ")];
                    let roots = self.attached();
                    if roots.is_empty() { a.push(self.dir.display().to_string()); } else { a.extend(roots.iter().map(|p| p.display().to_string())); }
                    if hex { a.push(s("--hex")); }
                    self.run_local(ctx, a);
                }
            }
            "report" => {
                let files = self.attached();
                if files.is_empty() {
                    self.push(Kind::Error, "! No file attached. Use /open <path>.");
                } else {
                    let run = rest.first() == Some(&"--run");
                    let jobs = files.iter().map(|f| { let mut a = vec![s("report"), f.display().to_string()]; if run { a.push(s("--run")); } a }).collect();
                    self.run_local_many(ctx, jobs);
                }
            }
            "bundle" | "zip" => {
                let mut a = vec![s("bundle")];
                if rest.contains(&"--sandbox") { a.push(s("--sandbox")); }
                if rest.contains(&"--copy") { a.push(s("--copy")); }
                self.run_local(ctx, a);
            }
            "share" => {
                let t = self.last_answer();
                self.share(&t);
            }
            "usage" => self.page = Page::Usage,
            "prompts" => self.page = Page::Prompts,
            "tools" => self.page = Page::Tools,
            "settings" => self.page = Page::Settings,
            "terms" => self.page = Page::Terms,
            "about" => self.page = Page::About,
            "clear" => { self.lines.clear(); self.banner(); }
            "new" => { self.new_chat(); }
            "stop" => self.stop(),
            "yolo" => {
                self.cfg.yolo = rest.first().map_or(!self.cfg.yolo, |v| *v == "on");
                self.push(Kind::Info, &format!("YOLO {} - the AI {} download, install and run scripts without asking", if self.cfg.yolo { "ON" } else { "off" }, if self.cfg.yolo { "will" } else { "will not" }));
            }
            "thinking" => {
                self.cfg.thinking = rest.first().map_or(!self.cfg.thinking, |v| *v == "on");
                self.push(Kind::Info, &format!("thinking {}", if self.cfg.thinking { "ON" } else { "off" }));
            }
            "retry" => self.retry_last(ctx),
            "export" => self.export_current(),
            "find" => {
                self.search = rest.join(" ");
                self.search_open = !self.search.is_empty();
            }
            "update" => {
                self.page = Page::Settings;
                if self.release.is_some() { self.open_download(); } else { self.check_update(ctx, true); }
            }
            "models" => { self.page = Page::Settings; self.fetch_models(ctx); }
            "privacy" => self.push(Kind::Out, crate::legal::CONSENT),
            "open" | "o" => match rest.first() {
                Some(&"last") => match self.last_written.clone() {
                    Some(p) => self.open_file(p),
                    None => self.push(Kind::Error, "! nothing written yet"),
                },
                Some(_) => {
                    let mut pb = PathBuf::from(rest.join(" ").trim().to_string());
                    if !pb.is_absolute() { pb = self.dir.join(&pb); }
                    self.open_file(pb);
                }
                None => self.push(Kind::Error, "! usage: /open <path>"),
            },
            "inspect" | "i" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("inspect"), f]) },
            "deobf" | "d" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("deobf"), f]) },
            "elf" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("elf"), f]) },
            "run" => if let Some(f) = self.need_file() {
                let mut a = vec![s("run"), f];
                if let Some(n) = rest.first().and_then(|x| parse_num(x)) { a.extend([s("--secs"), n.to_string()]); }
                self.run_local(ctx, a);
            },
            "beautify" | "pretty" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("beautify"), f]) },
            "minify" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("minify"), f]) },
            "dex" => if let Some(f) = self.need_file() {
                let mut a = vec![s("dex"), f];
                if let Some(q) = rest.first() { a.extend([s("--filter"), q.to_string()]); }
                self.run_local(ctx, a);
            },
            "termux" => {
                let cmd = "termux-setup-storage; cd ~/storage/downloads/kryptx_out && ls -l";
                copy(ctx, cmd);
                if crate::android_perm::open_package("com.termux") {
                    self.push(Kind::Info, &format!("Opened Termux. The command is on your clipboard (paste it there):\n{cmd}\nFiles the AI saves in Download/kryptx_out appear in ~/storage/downloads/kryptx_out."));
                } else {
                    self.push(Kind::Error, "! Termux is not installed. Get it from F-Droid or GitHub, then run /termux again.");
                }
            }
            "fix" => self.fix_everything(ctx),
            "clean" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("clean"), f]) },
            "html" => {
                let src = rest.first().map(|f| PathBuf::from(*f)).or_else(|| self.last_written.clone()).or_else(|| self.file.clone());
                match src {
                    Some(f) => self.run_local(ctx, vec![s("html"), f.display().to_string()]),
                    None => self.push(Kind::Error, "! Nothing to export. Run /full or /report first, or /html <file.md>."),
                }
            }
            "offline" => {
                self.cfg.offline = !self.cfg.offline;
                self.persist();
                let m = if self.cfg.offline { "Offline mode ON: plain messages run the built-in tools (full pipeline) on the attached file and never call an AI provider." } else { "Offline mode OFF: messages go to the AI again." };
                self.push(Kind::Info, m);
            }
            "shot" => self.attach_latest_shot(),
            "projects" | "project" => self.page = Page::Projects,
            "models" => {
                if rest.first() == Some(&"import") && rest.len() > 1 {
                    let path = PathBuf::from(rest[1..].join(" "));
                    self.mdl_import(&path);
                    let m = self.x.mdl_msg.clone();
                    self.push(Kind::Info, &m);
                } else {
                    self.page = Page::Settings;
                }
            }
            "skills" => self.page = Page::Skills,
            "skill" => match rest.first() {
                Some(n) => {
                    let n = crate::skills::slug(n);
                    if let Some(i) = self.cfg.skills_pin.iter().position(|x| *x == n) {
                        self.cfg.skills_pin.remove(i);
                        self.push(Kind::Info, &format!("skill {n} unpinned"));
                    } else {
                        self.cfg.skills_pin.push(n.clone());
                        self.cfg.skills_off.retain(|x| *x != n);
                        self.push(Kind::Info, &format!("skill {n} pinned: always in the AI prompt"));
                    }
                    self.persist();
                }
                None => self.page = Page::Skills,
            },
            "plan" => {
                self.cfg.plan_mode = !self.cfg.plan_mode;
                self.persist();
                self.push(Kind::Info, if self.cfg.plan_mode { "plan mode ON: the AI shows a plan and waits for Approve" } else { "plan mode OFF" });
            }
            "macro" | "m" => match rest.first() {
                Some(n) => self.run_macro(ctx, n),
                None => {
                    let l: Vec<String> = self.cfg.macros.iter().map(|(n, _)| n.clone()).collect();
                    self.push(Kind::Info, &if l.is_empty() { "no macros yet - create them in Skills > Macros".to_string() } else { format!("macros: {}", l.join(", ")) });
                }
            },
            "notes" => self.page = Page::Notes,
            "note" => if rest.is_empty() {
                self.page = Page::Notes;
            } else {
                let path = ai_bridge::notes_path(&chats::session_path(&self.chat_id));
                let line = format!("- {}\n", rest.join(" "));
                let _ = std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
                self.x.n_for.clear();
                self.push(Kind::Info, "noted (the AI will see it)");
            },
            "audit" => self.show_audit(),
            "view" | "cat" => match rest.first().map(|f| PathBuf::from(*f)).or_else(|| self.file.clone()) {
                Some(f) => self.view_file(f),
                None => self.push(Kind::Error, "! usage: /view <path>  (or attach a file first)"),
            },
            "scripts" | "tscripts" => self.page = Page::Scripts,
            "inbox" => {
                let n = self.import_inbox();
                self.push(Kind::Info, &if n == 0 { format!("nothing in {} (needs All files access)", extras::INBOX) } else { format!("imported {n} file(s) from the Termux inbox") });
            }
            "secrets" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("secrets"), f]) },
            "manifest" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("manifest"), f]) },
            "lstrings" | "hidden" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("lstrings"), f]) },
            "full" => if let Some(f) = self.need_file() { self.run_local(ctx, vec![s("full"), f]) },
            "device" => {
                let info = crate::devsh::device_info();
                self.push(Kind::Out, &format!("{info}insets (px): {:?}\nclipboard: {}", crate::android_perm::insets_debug(), crate::android_perm::clipboard_diag()));
            }
            "trun" => if rest.is_empty() {
                self.push(Kind::Info, "usage: /trun <command>   runs it inside Termux (see /termux for the one-time setup)");
            } else if crate::devsh::termux_run(&rest.join(" ")) {
                self.push(Kind::Info, "sent to Termux (it runs in Termux's own session)");
            } else {
                self.push(Kind::Error, "! could not reach Termux. One-time setup in Termux:\n  mkdir -p ~/.termux && echo 'allow-external-apps=true' >> ~/.termux/termux.properties\nthen restart Termux. Kryptx v1.7.6+ already declares the RUN_COMMAND permission; grant it in Android Settings > Apps > Kryptx > Permissions if asked.");
            },
            "smali" | "methods" => if let Some(f) = self.need_file() {
                match rest.first() {
                    Some(c) => self.run_local(ctx, vec![s("dex"), f, s("--class"), c.to_string()]),
                    None => self.push(Kind::Info, "usage: /smali <class name part>  (lists fields and methods with signatures)"),
                }
            },
            "patch" => if rest.len() >= 2 {
                if let (Some(f), Some(off)) = (self.need_file(), parse_num(&rest[0])) {
                    self.run_local(ctx, vec![s("patch"), f, s("--offset"), off.to_string(), s("--bytes"), rest[1..].join(" ")]);
                }
            } else {
                self.push(Kind::Info, "usage: /patch <offset> <hex bytes>   e.g. /patch 16 90 90 (offset in decimal)");
            },
            "diff" => {
                if let Some(f) = &self.file { self.cmp_a = f.display().to_string(); }
                if let Some(l) = &self.last_written { self.cmp_b = l.display().to_string(); }
                self.page = Page::Compare;
                self.compare();
            }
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
            "copy" => { copy(ctx, self.transcript.clone()); self.push(Kind::Info, "copied last output"); }
            "provider" => match rest.first() {
                Some(p) => {
                    let (e, m) = config::preset(p);
                    self.cfg.provider = p.to_string();
                    self.cfg.endpoint = e.into();
                    self.cfg.model = m.into();
                    self.models.clear();
                    self.push(Kind::Info, &format!("provider {p} · model {m}"));
                }
                None => self.push(Kind::Error, "! usage: /provider nvidia|groq|openrouter|openai|custom"),
            },
            "model" => if let Some(m) = rest.first() { self.cfg.model = m.to_string(); self.push(Kind::Info, &format!("model {m}")); },
            "endpoint" => if let Some(e) = rest.first() { self.cfg.endpoint = e.to_string(); self.push(Kind::Info, "endpoint saved"); },
            "key" => if let Some(k) = rest.first() { self.cfg.api_key = k.to_string(); self.push(Kind::Info, "API key saved (hidden)"); },
            "install" => {
                self.cfg.allow_install = rest.first() == Some(&"on");
                self.push(Kind::Info, &format!("AI package installs {}", if self.cfg.allow_install { "ALLOWED" } else { "blocked" }));
            }
            "zoom" => if let Some(z) = rest.first().and_then(|x| x.parse::<f32>().ok()) {
                self.cfg.zoom = z.clamp(0.6, 2.0);
                ctx.set_zoom_factor(self.cfg.zoom);
            },
            "kb" => if let Some(v) = rest.first().and_then(|x| x.parse::<f32>().ok()) { self.cfg.kb_lift = v.clamp(0.0, 600.0); self.cfg.auto_fit = false; },
            "safe" => if let (Some(t), Some(b)) = (rest.first().and_then(|x| x.parse::<f32>().ok()), rest.get(1).and_then(|x| x.parse::<f32>().ok())) {
                self.cfg.safe_top = t.clamp(0.0, 120.0);
                self.cfg.safe_bottom = b.clamp(0.0, 120.0);
                self.cfg.auto_fit = false;
            },
            "status" => {
                let k = if self.cfg.api_key.is_empty() { "not set" } else { "set" };
                let st = format!(
                    "v{VERSION} · provider {} · model {}\nendpoint {}\napi key {k} · installs {}\nruntime: {}\nfile: {}\nsandbox: {}\noutput: {}\nall-files access: {}",
                    self.cfg.provider, self.cfg.model, self.cfg.endpoint, if self.cfg.allow_install { "allowed" } else { "blocked" },
                    ai_bridge::runtime_name(), self.file.as_ref().map_or("none".into(), |f| f.display().to_string()),
                    config::sandbox_dir().display(), config::export_dir().display(), self.all_files
                );
                self.push(Kind::Out, &st);
            }
            other => {
                if self.cfg.macros.iter().any(|(n, _)| n == other) {
                    self.run_macro(ctx, other);
                } else {
                    self.push(Kind::Error, &format!("! unknown command /{other}  (try /help)"));
                }
            }
        }
    }

    /// First-run signer pinning + debug-build check. A changed signer means a re-signed or modified copy.
    fn startup_integrity(&mut self) {
        let mut warn: Vec<String> = Vec::new();
        if crate::android_perm::is_debuggable() {
            warn.push("This is a debuggable build. Install the release APK from GitHub.".into());
        }
        if let Some(sig) = crate::android_perm::signer_sha256() {
            if self.cfg.signer_pin.len() != 64 {
                self.cfg.signer_pin = sig;
                self.persist();
            } else if self.cfg.signer_pin != sig {
                warn.push(format!(
                    "The app's signing key changed ({}… -> {}…). This copy may be modified or from another source. Reinstall from github.com/{}/releases, or tap Trust if you re-signed it yourself.",
                    &self.cfg.signer_pin[..12],
                    &sig[..12],
                    self.cfg.repo
                ));
            }
        }
        if self.cfg.secure_window {
            crate::android_perm::set_secure(true);
        }
        self.integ_warn = warn.join("\n");
    }

    /// Builds the integrity report on a thread (hashing the APK takes a moment).
    pub(crate) fn verify_app(&self, ctx: &egui::Context) {
        let (out, ctx) = (self.integ_report.clone(), ctx.clone());
        if let Ok(mut g) = out.lock() {
            *g = "Verifying…".into();
        }
        std::thread::spawn(move || {
            let apk = crate::android_perm::apk_path();
            let sha = apk.as_deref().and_then(crate::android_perm::file_sha256).unwrap_or_else(|| "unavailable".into());
            let r = format!(
                "version: v{VERSION}\nsigner SHA-256: {}\nAPK SHA-256: {sha}\ninstalled by: {}\ndebuggable: {}\n\nCompare the signer value with the one printed by your keystore (keytool -list -v) and the APK hash with sha256sum of the release file.",
                crate::android_perm::signer_sha256().unwrap_or_else(|| "unavailable".into()),
                crate::android_perm::installer().unwrap_or_else(|| "sideloaded / unknown".into()),
                crate::android_perm::is_debuggable()
            );
            if let Ok(mut g) = out.lock() {
                *g = r;
            }
            ctx.request_repaint();
        });
    }

    /// "Fix everything": repairs settings, folders and screen fitting, then prints what it did.
    pub(crate) fn fix_everything(&mut self, ctx: &egui::Context) {
        let mut rep: Vec<String> = Vec::new();
        let ch = self.cfg.sanitize();
        if !ch.is_empty() {
            rep.push(format!("repaired settings: {}", ch.join(", ")));
        }
        if self.cfg.adj_top != 0.0 || self.cfg.adj_bottom != 0.0 {
            self.cfg.adj_top = 0.0;
            self.cfg.adj_bottom = 0.0;
            rep.push("cleared manual top/bottom adjust".into());
        }
        if !self.cfg.auto_fit {
            self.cfg.auto_fit = true;
            rep.push("turned auto-fit back on".into());
        }
        for (name, dir) in [("sandbox", config::sandbox_dir()), ("output", config::export_dir())] {
            if !dir.is_dir() {
                let _ = std::fs::create_dir_all(&dir);
                rep.push(format!("recreated {name} folder"));
            }
        }
        match crate::android_perm::insets_px() {
            Some((t, b, k)) => rep.push(format!("screen insets OK (top {t} px, bottom {b} px, keyboard {k} px)")),
            None => rep.push("screen insets unavailable - using fallback top space; adjust in Settings if needed".into()),
        }
        let (api, py) = (!self.cfg.api_key.is_empty() || self.cfg.provider == "custom", ai_bridge::runtime_name());
        rep.push(if api { "API key present".into() } else { "API key missing: open Settings".to_string() });
        rep.push(format!("AI engine: {py}"));
        if !crate::android_perm::has_all_files_access() {
            rep.push("all-files access is off: Files > Grant access".into());
        }
        self.check_update(ctx, false);
        rep.push("checking for updates...".into());
        self.persist();
        self.push(Kind::Out, &format!("Fix everything:\n- {}", rep.join("\n- ")));
    }

    // ---------- screen fitting ----------

    fn refresh_insets(&mut self, ctx: &egui::Context) {
        if !self.cfg.auto_fit {
            self.inset = (self.cfg.safe_top, self.cfg.safe_bottom, if self.input_focused { self.cfg.kb_lift } else { 0.0 });
            return;
        }
        let ppp = ctx.pixels_per_point().max(0.5);
        if let Some((top, bottom, ime)) = crate::android_perm::insets_px() {
            let (t, b, k) = (top as f32 / ppp, bottom as f32 / ppp, ime as f32 / ppp);
            let h = ctx.screen_rect().height();
            if k <= 0.0 || self.base_h <= 0.0 {
                self.base_h = self.base_h.max(h);
                if k <= 0.0 {
                    self.base_h = h;
                }
            }
            // If the window already shrank for the keyboard, adding a lift would offset twice.
            let resized = k > 0.0 && self.base_h - h > k * 0.5;
            self.inset = if resized {
                (t.max(24.0), 8.0, 0.0)
            } else {
                // keyboard height already includes the navigation bar
                (t.max(24.0), b.max(8.0), (k - b).max(0.0))
            };
            self.inset.0 = self.inset.0.min(80.0); // no phone has a status bar taller than this: ignore a bad reading
            // manual nudge from Settings for devices where detection is slightly off
            self.inset.0 = (self.inset.0 + self.cfg.adj_top).max(0.0);
            self.inset.1 = (self.inset.1 + self.cfg.adj_bottom).max(0.0);
        } else {
            // insets unavailable: fall back to the manual values
            self.inset = (self.cfg.safe_top, self.cfg.safe_bottom, if self.input_focused { self.cfg.kb_lift } else { 0.0 });
        }
        // keyboard height can change at any moment while typing; otherwise a slow poll is plenty
        let ms = if self.input_focused { 250 } else if self.cfg.battery_saver { 3000 } else { 1000 };
        ctx.request_repaint_after(std::time::Duration::from_millis(ms));
    }

    // ---------- chat rendering ----------

    fn render_chat(&mut self, ui: &mut egui::Ui) {
        let (p, fs) = (self.pal, self.cfg.font_size);
        let ctx = ui.ctx().clone();
        if let Some(m) = ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::new("kx_save_msg"))) {
            self.push(if m.starts_with('!') { Kind::Error } else { Kind::Info }, &format!("{m} (path copied)"));
        }
        if self.search_open {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("search this chat").desired_width((ui.available_width() - 70.0).max(80.0)));
                if ui.button("Close").clicked() {
                    self.search_open = false;
                    self.search.clear();
                }
            });
        }
        self.plan_bar(ui);
        let jump = std::mem::take(&mut self.x.jump_bottom);
        let q = self.search.to_lowercase();
        let mut sel_req: Option<usize> = None;
        let mut sel_click: Option<usize> = None;
        let mut edit_req: Option<(String, bool)> = None;
        let mut ai_act: Option<(char, String)> = None;
        let mut file_card: Option<(char, PathBuf)> = None;
        let sel_mode = self.sel_mode;
        let claude = self.claude_look();
        let (lo, hi) = match (self.sel_a, self.sel_b) {
            (Some(a), Some(b)) => (a.min(b), a.max(b)),
            _ => (usize::MAX, 0),
        };
        egui::ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(q.is_empty() && !sel_mode).show(ui, |ui| {
            let side = ((ui.available_width() - 760.0) / 2.0).max(0.0);
            egui::Frame::none().outer_margin(egui::Margin::symmetric(side, 0.0)).show(ui, |ui| {
            if sel_mode {
                ui.label(RichText::new("Select mode: tap a line to start, tap another to end. Then Copy.").small().color(p.gold));
                for (i, l) in self.lines.iter().enumerate() {
                    let bg = if i >= lo && i <= hi { Color32::from_rgba_unmultiplied(239, 92, 44, 70) } else { Color32::TRANSPARENT };
                    let col = match l.kind {
                        Kind::User => p.accent,
                        Kind::Tool => p.gold,
                        Kind::Error => p.red,
                        Kind::Result | Kind::Info | Kind::Think => p.dim,
                        _ => p.cream,
                    };
                    let r = ui.add(egui::Label::new(RichText::new(&l.text).monospace().size(fs).color(col).background_color(bg)).wrap().sense(egui::Sense::click()));
                    if r.clicked() {
                        sel_click = Some(i);
                    }
                }
                return;
            }
            if !q.is_empty() {
                let hits: Vec<&Line> = self.lines.iter().filter(|l| l.text.to_lowercase().contains(&q)).collect();
                ui.label(RichText::new(format!("{} matching lines", hits.len())).small().color(p.dim));
                for l in hits {
                    Self::render_plain(ui, &ctx, l, p, fs);
                }
                return;
            }
            if !self.busy && self.lines.iter().all(|l| matches!(l.kind, Kind::Banner | Kind::Info)) {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    if !self.claude_look() {
                        ui.label(RichText::new("{ ||| }").size(34.0).strong().color(p.accent));
                    }
                    if self.claude_look() {
                        spark(ui, 34.0, p.accent, 0.3);
                    }
                    ui.label(RichText::new(self.greeting()).size(26.0).color(p.cream));
                    ui.label(RichText::new("How can I help you today?").size(16.0).color(p.dim));
                    ui.label(RichText::new("Attach a Lua, APK or binary file, then ask. I run the tools and scripts for you.").size(13.0).color(p.dim));
                });
                ui.add_space(12.0);
                for (title, prompt) in [
                    ("Deobfuscate a Lua script", "Deobfuscate the attached Lua script step by step and give me the clean code."),
                    ("Analyze an APK", "Analyze the attached APK: permissions, exported components, native libraries and any secrets."),
                    ("Find hidden strings and URLs", "Find hidden strings, URLs and keys in the attached file and explain what they do."),
                    ("Write and run a script", "Write a small Python script in the workspace that helps with this file, run it and show the output."),
                ] {
                    if ui.add_sized([ui.available_width(), 44.0], egui::Button::new(RichText::new(title).size(15.0)).fill(p.card).stroke(ol(p)).rounding(Rounding::same(14.0))).clicked() {
                        self.input = prompt.to_string();
                    }
                }
                if !crate::termux::ready() {
                    ui.add_space(6.0);
                    ui.add(egui::Label::new(RichText::new("The AI runs inside Termux. Set it up once: ☰ > Settings > Termux.").color(p.gold)).wrap());
                    if ui.button("Open Termux setup").clicked() {
                        self.page = Page::Settings;
                    }
                }
                ui.add_space(10.0);
            }
            let n = self.lines.len();
            let mut i = 0;
            while i < n {
                let kind = self.lines[i].kind;
                match kind {
                    Kind::User => {
                        ui.add_space(10.0);
                        let maxw = ui.available_width() * 0.86;
                        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                        ui.set_max_width(maxw);
                        egui::Frame::none().fill(if claude { p.card } else { Color32::from_rgba_unmultiplied(239, 92, 44, 38) }).stroke(if claude { egui::Stroke::NONE } else { ol(p) }).rounding(Rounding::same(18.0)).inner_margin(egui::Margin::symmetric(12.0, 9.0)).show(ui, |ui| {
                            let r = ui.add(egui::Label::new(RichText::new(&self.lines[i].text).size(fs + 1.0).color(p.cream)).wrap().sense(egui::Sense::click()));
                            let t = self.lines[i].text.clone();
                            r.context_menu(|ui| {
                                if ui.button("Copy").clicked() {
                                    copy(&ctx, t.clone());
                                    ui.close_menu();
                                }
                                if ui.button("Select text…").clicked() {
                                    req_select(&ctx, t.clone());
                                    ui.close_menu();
                                }
                                if ui.button("Select from here").clicked() {
                                    sel_req = Some(i);
                                    ui.close_menu();
                                }
                                if ui.button("Edit and resend").clicked() {
                                    edit_req = Some((t.clone(), false));
                                    ui.close_menu();
                                }
                                if ui.button("Resend").clicked() {
                                    edit_req = Some((t.clone(), true));
                                    ui.close_menu();
                                }
                            });
                        });
                        });
                        i += 1;
                    }
                    Kind::Tool => {
                        // tool step: collapsible card holding its result lines
                        let mut j = i + 1;
                        while j < n && self.lines[j].kind == Kind::Result {
                            j += 1;
                        }
                        let head = self.lines[i].text.trim_start_matches("● ").to_string();
                        let preview = self.lines.get(i + 1).filter(|_| j > i + 1).map(|l| crate::util::short(l.text.trim_start_matches("  └").trim(), 46)).unwrap_or_default();
                        let mut job = egui::text::LayoutJob::default();
                        job.append(if j > i + 1 { "✓ " } else { "○ " }, 0.0, egui::TextFormat { font_id: FontId::monospace(fs), color: p.gold, ..Default::default() });
                        job.append(&crate::util::short(&head, 60), 0.0, egui::TextFormat { font_id: FontId::monospace(fs), color: p.gold, ..Default::default() });
                        if !preview.is_empty() {
                            job.append(&format!("   {preview}"), 0.0, egui::TextFormat { font_id: FontId::monospace(fs - 2.0), color: p.dim, ..Default::default() });
                        }
                        egui::CollapsingHeader::new(job).id_salt(("step", i)).default_open(false).show(ui, |ui| {
                            for l in &self.lines[i + 1..j] {
                                ui.add(egui::Label::new(RichText::new(l.text.trim_start_matches("  └ ").trim_start_matches("    ")).monospace().size(fs - 1.0).color(p.dim)).wrap());
                            }
                        });
                        i = j;
                    }
                    Kind::Text => {
                        let mut j = i;
                        while j < n && self.lines[j].kind == Kind::Text {
                            j += 1;
                        }
                        if self.lines[i..j].iter().all(|l| l.text.trim().is_empty()) {
                            i = j;
                            continue;
                        }
                        ui.add_space(6.0);
                        if i == 0 || matches!(self.lines[i - 1].kind, Kind::User | Kind::Info | Kind::Banner) {
                            ui.horizontal(|ui| {
                                if claude {
                                    spark(ui, 16.0, p.accent, 0.3);
                                } else {
                                    ui.label(RichText::new("Kryptx").small().strong().color(p.accent));
                                }
                            });
                        }
                        ui.horizontal(|ui| {
                            ui.add_space(2.0);
                            ui.vertical(|ui| {
                                Self::render_run(ui, &ctx, &self.lines[i..j], p, fs);
                            });
                        });
                        let last_run = !self.busy && !self.lines[j..].iter().any(|l| l.kind == Kind::Text);
                        if last_run {
                            let body = self.lines[i..j].iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
                            ui.horizontal(|ui| {
                                for (c, label) in [('c', "Copy"), ('r', "Retry"), ('s', "Select"), ('h', "Share"), ('f', "Save")] {
                                    if ui.add(egui::Button::new(RichText::new(label).small().color(p.dim)).frame(false)).clicked() {
                                        ai_act = Some((c, body.clone()));
                                    }
                                }
                            });
                            for f in self.x.out_files.clone() {
                                let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                                let size = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
                                egui::Frame::none().fill(p.card).stroke(ol(p)).rounding(Rounding::same(10.0)).inner_margin(egui::Margin::same(8.0)).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(RichText::new(crate::util::short(&name, 28)).strong().color(p.cream));
                                        ui.label(RichText::new(crate::util::human_size(size)).small().color(p.dim));
                                        if ui.small_button("Open").clicked() {
                                            file_card = Some(('o', f.clone()));
                                        }
                                        if ui.small_button("Attach").clicked() {
                                            file_card = Some(('a', f.clone()));
                                        }
                                        if ui.small_button("Copy path").clicked() {
                                            file_card = Some(('p', f.clone()));
                                        }
                                    });
                                });
                            }
                        }
                        i = j;
                    }
                    Kind::Out => {
                        let mut j = i;
                        while j < n && self.lines[j].kind == Kind::Out {
                            j += 1;
                        }
                        let body = self.lines[i..j].iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
                        egui::Frame::none().fill(p.card).stroke(ol(p)).rounding(Rounding::same(8.0)).inner_margin(egui::Margin::same(8.0)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("output").small().color(p.dim));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Copy").clicked() {
                                        copy(&ctx, body.clone());
                                    }
                                });
                            });
                            ui.add(egui::Label::new(RichText::new(&body).monospace().size(fs - 1.0).color(p.cream)).wrap());
                        });
                        i = j;
                    }
                    _ => {
                        // the start-up banner is replaced by the greeting; never show it under the chat
                        let t = self.lines[i].text.as_str();
                        let old_banner = i < 4
                            && (kind == Kind::Banner
                                || t.starts_with("AI terminal for Lua")
                                || t.starts_with("Open ☰ > Files")
                                || t.starts_with("mode: yolo"));
                        if !old_banner {
                            Self::render_plain(ui, &ctx, &self.lines[i], p, fs);
                        }
                        i += 1;
                    }
                }
            }
            if !self.partial.is_empty() {
                ui.add(egui::Label::new(RichText::new(&self.partial).monospace().size(fs).color(p.cream)).wrap());
            }
            if jump {
                ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
            }
            if self.busy {
                ui.add_space(4.0);
                if !self.live_think.is_empty() {
                    ui.add(egui::Label::new(RichText::new(format!("~ {}", self.live_think.replace('\n', " "))).italics().size(fs - 1.0).color(p.dim)).wrap());
                }
                if !self.live.is_empty() {
                    ui.add(egui::Label::new(RichText::new(format!("▌{}", self.live)).monospace().size(fs - 2.0).color(p.dim)).wrap());
                }
                if let Some(step) = self.lines.iter().rev().take(12).find(|l| l.kind == Kind::Tool) {
                    ui.label(RichText::new(format!("Now: {}", crate::util::short(step.text.trim_start_matches("● "), 54))).small().color(p.gold));
                }
                ui.horizontal(|ui| {
                    busy_dots(ui, self.pal.accent, self.cfg.battery_saver);
                    let secs = self.run_start.map(|t| t.elapsed().as_secs()).unwrap_or(0);
                    ui.label(RichText::new(format!("Thinking… {secs}s")).size(fs - 1.0).color(p.dim));
                });
            }
            });
        });
        if let Some((c, body)) = ai_act {
            match c {
                'c' => copy(&ctx, body.trim().to_string()),
                's' => req_select(&ctx, body),
                'h' => self.share(&body),
                'r' if !self.busy && !self.last_prompt.is_empty() => {
                    self.input = self.last_prompt.clone();
                    self.x.resend = true;
                }
                'f' => {
                    let dir = config::export_dir();
                    let path = dir.join(format!("reply_{}.md", chats::now()));
                    let msg = match crate::util::write_atomic(&path, &body) {
                        Ok(_) => format!("Saved {}", path.display()),
                        Err(e) => format!("! cannot save: {e}"),
                    };
                    self.push(if msg.starts_with('!') { Kind::Error } else { Kind::Info }, &msg);
                }
                _ => {}
            }
        }
        if let Some((c, f)) = file_card {
            match c {
                'o' => self.view_file(f),
                'a' => self.add_file(f),
                _ => copy(&ctx, f.display().to_string()),
            }
        }
        if let Some((t, resend)) = edit_req {
            if !self.busy {
                self.input = t;
                if resend {
                    self.x.resend = true;
                }
            }
        }
        if let Some(i) = sel_req {
            self.sel_mode = true;
            self.sel_a = Some(i);
            self.sel_b = Some(i);
        }
        if let Some(i) = sel_click {
            if self.sel_a.is_none() || self.sel_a != self.sel_b {
                self.sel_a = Some(i);
                self.sel_b = Some(i);
            } else {
                self.sel_b = Some(i);
            }
        }
    }

    /// A run of AI answer lines: Markdown text with fenced code blocks (syntax coloured, Copy button).
    fn render_run(ui: &mut egui::Ui, ctx: &egui::Context, run: &[Line], p: Pal, fs: f32) {
        let mut prose: Vec<&str> = Vec::new();
        let mut i = 0;
        let flush = |ui: &mut egui::Ui, prose: &mut Vec<&str>| {
            while prose.last().map_or(false, |l| l.trim().is_empty()) {
                prose.pop();
            }
            while prose.first().map_or(false, |l| l.trim().is_empty()) {
                prose.remove(0);
            }
            if !prose.is_empty() {
                let r = ui.add(egui::Label::new(render::markdown(prose, fs, p)).wrap().sense(egui::Sense::click()));
                let text = prose.join("\n");
                let c2 = ui.ctx().clone();
                r.context_menu(|ui| {
                    if ui.button("Copy text").clicked() {
                        copy(&c2, text.clone());
                        ui.close_menu();
                    }
                    if ui.button("Select text…").clicked() {
                        req_select(&c2, text.clone());
                        ui.close_menu();
                    }
                    if ui.button("Share").clicked() {
                        crate::android_perm::share_text("Kryptx", &text);
                        ui.close_menu();
                    }
                });
                prose.clear();
            }
        };
        while i < run.len() {
            let t = run[i].text.trim_start();
            if t.starts_with("```") {
                flush(ui, &mut prose);
                let lang = t.trim_start_matches('`').trim().to_string();
                let mut j = i + 1;
                let mut code = Vec::new();
                while j < run.len() && !run[j].text.trim_start().starts_with("```") {
                    code.push(run[j].text.as_str());
                    j += 1;
                }
                let body = code.join("\n");
                egui::Frame::none().fill(p.bg).stroke(ol(p)).rounding(Rounding::same(8.0)).inner_margin(egui::Margin::same(8.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if lang.is_empty() { "code" } else { lang.as_str() }).small().color(p.dim));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Copy").clicked() {
                                copy(ctx, body.clone());
                            }
                            if ui.small_button("Select").clicked() {
                                req_select(ctx, body.clone());
                            }
                            if ui.small_button("Save").on_hover_text("save this code as a file in the output folder").clicked() {
                                let ext = match lang.to_lowercase().as_str() {
                                    "lua" | "luau" => "lua",
                                    "python" | "py" => "py",
                                    "sh" | "bash" | "shell" => "sh",
                                    "json" => "json",
                                    "java" => "java",
                                    "kotlin" | "kt" => "kt",
                                    "c" => "c",
                                    "cpp" | "c++" => "cpp",
                                    "rust" | "rs" => "rs",
                                    _ => "txt",
                                };
                                let dir = config::export_dir();
                                let _ = std::fs::create_dir_all(&dir);
                                let path = dir.join(format!("snippet_{}.{ext}", chats::now()));
                                let msg = match crate::util::write_atomic(&path, &body) {
                                    Ok(_) => format!("Saved {}", path.display()),
                                    Err(e) => format!("! cannot save: {e}"),
                                };
                                copy(ctx, path.display().to_string());
                                ctx.data_mut(|d| d.insert_temp(egui::Id::new("kx_save_msg"), msg));
                            }
                        });
                    });
                    egui::ScrollArea::horizontal().id_salt(("code", i)).show(ui, |ui| {
                        ui.add(egui::Label::new(render::highlight(&body, &lang, fs, p)).extend());
                    });
                });
                i = j + 1;
            } else {
                prose.push(run[i].text.as_str());
                i += 1;
            }
        }
        flush(ui, &mut prose);
    }

    fn render_plain(ui: &mut egui::Ui, ctx: &egui::Context, l: &Line, p: Pal, fs: f32) {
        let (col, size) = match l.kind {
            Kind::User => (p.accent, fs),
            Kind::Tool => (p.gold, fs),
            Kind::Result | Kind::Info => (p.dim, fs - 1.0),
            Kind::Think => (p.dim, fs - 1.0),
            Kind::Error => (p.red, fs),
            Kind::Banner => (p.accent, fs + 5.0),
            _ => (p.cream, fs),
        };
        let txt = match l.kind {
            Kind::User => format!("> {}", l.text),
            Kind::Think => l.text.clone(),
            _ => l.text.clone(),
        };
        let mut rt = RichText::new(txt).monospace().size(size).color(col);
        if l.kind == Kind::Think {
            rt = rt.italics();
        }
        if matches!(l.kind, Kind::User | Kind::Banner) {
            rt = rt.strong();
        }
        let r = ui.add(egui::Label::new(rt).wrap().sense(egui::Sense::click()));
        let text = l.text.clone();
        r.context_menu(|ui| {
            if ui.button("Copy line").clicked() {
                copy(ctx, text.clone());
                ui.close_menu();
            }
            if ui.button("Select text…").clicked() {
                req_select(ctx, text.clone());
                ui.close_menu();
            }
        });
    }

    fn input_bar(&mut self, ui: &mut egui::Ui) -> bool {
        let (p, mut submit) = (self.pal, false);
        let mut chip = None::<&str>;
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 3.0);
        ui.spacing_mut().button_padding = egui::vec2(8.0, 2.0);
        ui.spacing_mut().interact_size.y = 26.0;
        scroll_row(ui, "kx_row1", |ui| {
            ui.menu_button("⋯ Menu", |ui| {
                compact_menu(ui);
                ui.set_min_width(190.0);
                ui.menu_button("Analyze", |ui| {
                    for (label, cmd) in CHIPS.iter().filter(|(l, _)| *l != "New") {
                        if ui.button(*label).clicked() {
                            chip = Some(*cmd);
                            ui.close_menu();
                        }
                    }
                });
                ui.menu_button("Reply", |ui| {
                    let can = !self.busy && self.lines.last().map_or(false, |l| matches!(l.kind, Kind::Text | Kind::Info));
                    for (label, prompt) in [("Continue", "Continue where you stopped."), ("Explain more", "Explain that in more detail, step by step."), ("Shorter", "Say that again in 5 short bullet points."), ("Save as file", "Save your result as a file and tell me its name.")] {
                        if ui.add_enabled(can, egui::Button::new(label)).clicked() {
                            chip = Some(prompt);
                            ui.close_menu();
                        }
                    }
                    if ui.add_enabled(!self.last_prompt.is_empty(), egui::Button::new("Edit last message")).clicked() {
                        self.input = self.last_prompt.clone();
                        ui.close_menu();
                    }
                });
                ui.menu_button("Chat", |ui| {
                    if ui.button("New chat").clicked() {
                        chip = Some("/new");
                        ui.close_menu();
                    }
                    if ui.button("Find in chat").clicked() {
                        self.search_open = !self.search_open;
                        ui.close_menu();
                    }
                    if ui.button("Select lines").clicked() {
                        self.sel_mode = true;
                        self.sel_a = None;
                        self.sel_b = None;
                        ui.close_menu();
                    }
                    if ui.button("Select text of last reply").clicked() {
                        let t = self.last_answer();
                        req_select(ui.ctx(), t);
                        ui.close_menu();
                    }
                    if ui.button("Copy last reply").clicked() {
                        let t = self.last_answer();
                        copy(ui.ctx(), t.trim().to_string());
                        ui.close_menu();
                    }
                    if ui.button("Share last reply").clicked() {
                        let t = self.last_answer();
                        self.share(&t);
                        ui.close_menu();
                    }
                    if ui.button("Export chat").clicked() {
                        chip = Some("/export");
                        ui.close_menu();
                    }
                });
                ui.menu_button("Attach", |ui| {
                    if ui.button("Pick files").clicked() {
                        chip = Some("/files");
                        ui.close_menu();
                    }
                    if ui.button("Latest screenshot").clicked() {
                        chip = Some("/shot");
                        ui.close_menu();
                    }
                });
                ui.separator();
                if ui.checkbox(&mut self.keys_open, "Key rows (ESC, TAB, arrows)").changed() {
                    ui.close_menu();
                }
                if ui.checkbox(&mut self.cfg.plan_mode, "Plan first").changed() {
                    self.persist();
                    ui.close_menu();
                }
                if ui.checkbox(&mut self.cfg.offline, "Offline mode").changed() {
                    self.persist();
                    ui.close_menu();
                }
            });
            if ui.small_button(if self.cfg.plan_mode { "Plan: on" } else { "Plan: off" }).clicked() {
                self.cfg.plan_mode = !self.cfg.plan_mode;
                self.persist();
            }
            if !self.busy && !self.last_prompt.is_empty() && ui.small_button("Retry").clicked() {
                chip = Some("/retry");
            }
            if self.cfg.offline {
                ui.label(RichText::new("offline").small().color(p.gold));
            }
            if ui.small_button("Latest").clicked() {
                self.x.jump_bottom = true;
            }
        });
        // Termux-style key rows 2 and 3: ESC TAB CTRL arrows HOME END + symbols
        let kid = egui::Id::new("kx_input");
        let ctx3 = ui.ctx().clone();
        if self.keys_open {
        scroll_row(ui, "kx_row2", |ui| {
            let big = |s: &str| egui::Button::new(RichText::new(s).monospace().size(14.0).strong()).min_size(egui::vec2(34.0, 28.0));
            if ui.add(big("ESC")).clicked() {
                if self.sel_mode {
                    self.sel_mode = false;
                    self.sel_a = None;
                    self.sel_b = None;
                } else {
                    self.undo = self.input.clone();
                    self.input.clear();
                }
                self.ctrl = false;
            }
            if ui.add(big("TAB")).clicked() && self.input.starts_with('/') && !self.input.contains(' ') {
                let hits: Vec<&&str> = SLASH_CMDS.iter().filter(|c| c.starts_with(self.input.as_str())).collect();
                match hits.len() {
                    0 => {}
                    1 => self.input = format!("{} ", hits[0]),
                    _ => {
                        let first = hits[0];
                        let mut n = self.input.len();
                        while hits.iter().all(|h| h.len() > n && h.as_bytes()[n] == first.as_bytes()[n]) {
                            n += 1;
                        }
                        self.input = first[..n].to_string();
                        let list = hits.iter().map(|h| h.to_string()).collect::<Vec<_>>().join("  ");
                        self.push(Kind::Info, &list);
                    }
                }
            }
            let ctrl_label = if self.ctrl { "[CTRL]" } else { "CTRL" };
            if ui.add(big(ctrl_label)).clicked() {
                self.ctrl = !self.ctrl;
            }
            let n = self.input.chars().count();
            let cur = egui::TextEdit::load_state(&ctx3, kid).and_then(|s| s.cursor.char_range()).map(|r| r.primary.index).unwrap_or(n).min(n);
            let mut goto = None::<(usize, usize)>;
            if ui.add(big("←")).clicked() {
                goto = Some((cur.saturating_sub(1), cur.saturating_sub(1)));
            }
            if ui.add(big("→")).clicked() {
                goto = Some(((cur + 1).min(n), (cur + 1).min(n)));
            }
            if ui.add(big("HOME")).clicked() {
                goto = Some((0, 0));
            }
            if ui.add(big("END")).clicked() {
                goto = Some((n, n));
            }
            if ui.add(big("↑")).clicked() && !self.hist.is_empty() {
                let i = match self.hist_i {
                    None => self.hist.len() - 1,
                    Some(i) => i.saturating_sub(1),
                };
                self.hist_i = Some(i);
                self.input = self.hist[i].clone();
            }
            if ui.add(big("↓")).clicked() {
                match self.hist_i {
                    Some(i) if i + 1 < self.hist.len() => {
                        self.hist_i = Some(i + 1);
                        self.input = self.hist[i + 1].clone();
                    }
                    _ => {
                        self.hist_i = None;
                        self.input.clear();
                    }
                }
            }
            if let Some((a, b)) = goto {
                if let Some(mut st) = egui::TextEdit::load_state(&ctx3, kid) {
                    let r = egui::text::CCursorRange::two(egui::text::CCursor::new(a), egui::text::CCursor::new(b));
                    st.cursor.set_char_range(Some(r));
                    st.store(&ctx3, kid);
                }
            }
            if self.ctrl {
                let mut used = true;
                if ui.add(big("C")).clicked() {
                    copy(&ctx3, self.input.clone());
                } else if ui.add(big("V")).clicked() {
                    if let Some(t) = crate::android_perm::clipboard_text() {
                        self.undo = self.input.clone();
                        self.input.push_str(t.trim());
                    }
                } else if ui.add(big("A")).clicked() {
                    if let Some(mut st) = egui::TextEdit::load_state(&ctx3, kid) {
                        let r = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n));
                        st.cursor.set_char_range(Some(r));
                        st.store(&ctx3, kid);
                    }
                } else if ui.add(big("L")).clicked() {
                    chip = Some("/clear");
                } else if ui.add(big("Z")).clicked() {
                    std::mem::swap(&mut self.input, &mut self.undo);
                } else {
                    used = false;
                }
                if used {
                    self.ctrl = false;
                }
            }
        });
        scroll_row(ui, "kx_row3", |ui| {
            for k in ["/", "-", "_", "|", "~", ".", ":", "=", "\"", "'", "(", ")", "{", "}", "[", "]", "<", ">", "$", "&", "*", "#"] {
                if ui.add(egui::Button::new(RichText::new(k).monospace().size(14.0)).min_size(egui::vec2(30.0, 28.0))).clicked() {
                    self.input.push_str(k);
                }
            }
        });
        }
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
        ui.spacing_mut().button_padding = egui::vec2(10.0, 6.0);
        ui.spacing_mut().interact_size.y = 34.0;
        if !self.ws_note().is_empty() {
            ui.label(RichText::new(self.ws_note()).small().color(p.gold));
        }
        let side = ((ui.available_width() - 760.0) / 2.0).max(0.0);
        egui::Frame::none().outer_margin(egui::Margin::symmetric(side, 0.0)).show(ui, |ui| {
        egui::Frame::none().fill(if self.claude_look() { p.panel } else { p.card }).stroke(if self.claude_look() { egui::Stroke::new(1.0_f32, dk(p.dim, 0.5)) } else { ol(p) }).rounding(Rounding::same(22.0)).inner_margin(egui::Margin::symmetric(12.0, 8.0)).show(ui, |ui| {
            let r = ui.add(egui::TextEdit::multiline(&mut self.input).id(kid).hint_text("How can I help you today?").frame(false).desired_rows(2).font(FontId::proportional(16.0)).desired_width(f32::INFINITY));
            self.input_focused = r.has_focus();
            let mut paste = std::mem::take(&mut self.x.paste_req);
            let ctx2 = ui.ctx().clone();
            r.context_menu(|ui| edit_menu(ui, &ctx2, kid, &mut self.input, &mut paste));
            if paste {
                match crate::android_perm::clipboard_text() {
                    Some(t) => insert_at_cursor(&ctx2, kid, &mut self.input, t.lines().collect::<Vec<_>>().join(" ").trim()),
                    None => self.push(Kind::Error, "! Clipboard is empty or Android blocked reading it. Settings > Test clipboard shows why."),
                }
            }
            // desktop: Enter sends, Shift+Enter makes a new line; Ctrl/Cmd+Enter sends everywhere
            let (enter, shift, cmd) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.modifiers.shift, i.modifiers.command));
            if r.has_focus() && enter && (cmd || (!cfg!(target_os = "android") && !shift)) {
                while self.input.ends_with('\n') {
                    self.input.pop();
                }
                submit = true;
            }
            ui.horizontal(|ui| {
                ui.menu_button(RichText::new("+").size(20.0).strong().color(p.dim), |ui| {
                    compact_menu(ui);
                    if ui.button("Pick files").clicked() {
                        chip = Some("/files");
                        ui.close_menu();
                    }
                    if ui.button("Latest screenshot").clicked() {
                        chip = Some("/shot");
                        ui.close_menu();
                    }
                    if ui.button("Paste").clicked() {
                        self.x.paste_req = true;
                        ui.close_menu();
                    }
                });
                ui.label(RichText::new(format!("{} · {}", self.cfg.provider, crate::util::short(&self.cfg.model, 30))).small().color(p.dim));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.busy || self.auto_at.is_some() {
                        if ui.add(egui::Button::new(RichText::new("■").size(15.0).color(Color32::WHITE)).fill(p.red).rounding(Rounding::same(16.0)).min_size(egui::vec2(34.0, 34.0))).on_hover_text("Stop").clicked() {
                            self.stop();
                        }
                    } else if ui.add(egui::Button::new(RichText::new("↑").size(18.0).strong().color(Color32::WHITE)).fill(p.accent).rounding(Rounding::same(16.0)).min_size(egui::vec2(34.0, 34.0))).on_hover_text("Send").clicked() {
                        submit = true;
                    }
                });
            });
        });
        });
        if let Some(c) = chip {
            if !self.busy {
                self.input = c.to_string();
                submit = true;
            }
        }
        submit
    }

    /// True for the warm "Claude" themes (flat bubbles, spark icon, centered column).
    fn claude_look(&self) -> bool {
        self.cfg.theme.starts_with("claude")
    }

    fn greeting(&self) -> String {
        let hello = if cfg!(target_os = "android") {
            match chats::local_hour() {
                0..=4 => "Good night",
                5..=11 => "Good morning",
                12..=17 => "Good afternoon",
                _ => "Good evening",
            }
        } else {
            "Hello"
        };
        if self.cfg.user_name.trim().is_empty() { hello.to_string() } else { format!("{hello}, {}", self.cfg.user_name.trim()) }
    }

    /// "Workspace: Kryptx_out" while the private sandbox is denied (or when chosen in Settings).
    fn ws_note(&self) -> String {
        if self.x.ws_label.is_empty() {
            String::new()
        } else {
            format!("Workspace: {} (private sandbox was not accessible)", self.x.ws_label)
        }
    }

    /// Files created in the output folder since `t0` (newest first, at most 5).
    fn new_outputs(t0: Option<std::time::SystemTime>) -> Vec<PathBuf> {
        let Some(t0) = t0 else { return Vec::new() };
        let mut v: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(config::export_dir())
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| {
                        let m = e.metadata().ok()?;
                        let t = m.modified().ok()?;
                        (m.is_file() && t >= t0 && !e.file_name().to_string_lossy().starts_with('.')).then(|| (t, e.path()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by(|a, b| b.0.cmp(&a.0));
        v.into_iter().take(5).map(|x| x.1).collect()
    }

    fn selection_bar(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let n = self.lines.len();
        let (lo, hi) = match (self.sel_a, self.sel_b) {
            (Some(a), Some(b)) => (a.min(b).min(n.saturating_sub(1)), a.max(b).min(n.saturating_sub(1))),
            _ => (0, 0),
        };
        let has = self.sel_a.is_some() && n > 0;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(if has { format!("{} line(s) selected", hi - lo + 1) } else { "nothing selected".to_string() }).color(p.gold));
        });
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(has, egui::Button::new("Copy").fill(p.accent)).clicked() {
                let t = self.lines[lo..=hi].iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
                copy(ui.ctx(), t);
                self.sel_mode = false;
                self.push(Kind::Info, "copied selection");
            }
            if ui.button("Select all").clicked() && n > 0 {
                self.sel_a = Some(0);
                self.sel_b = Some(n - 1);
            }
            if ui.add_enabled(has, egui::Button::new("Share")).clicked() {
                let t = self.lines[lo..=hi].iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
                self.share(&t);
            }
            if ui.button("Copy all").clicked() {
                let t = self.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
                copy(ui.ctx(), t);
                self.sel_mode = false;
            }
            if ui.button("Cancel").clicked() {
                self.sel_mode = false;
                self.sel_a = None;
                self.sel_b = None;
            }
        });
    }

    fn apply_style(&self, ctx: &egui::Context) {
        let p = self.pal;
        let mut v = if matches!(self.cfg.theme.as_str(), "light" | "claude") { egui::Visuals::light() } else { egui::Visuals::dark() };
        v.panel_fill = p.bg;
        v.window_fill = p.panel;
        v.extreme_bg_color = p.card;
        v.override_text_color = Some(p.cream);
        v.widgets.inactive.rounding = Rounding::same(6.0);
        v.widgets.inactive.weak_bg_fill = p.card;
        v.selection.bg_fill = p.accent;
        if !matches!(self.cfg.theme.as_str(), "light" | "claude") && !self.claude_look() {
            // thin, dark-red outlines only on interactive widgets and cards; separators stay almost invisible
            let line = egui::Stroke::new(0.8_f32, dk(p.accent, 0.45));
            let hot = egui::Stroke::new(1.0_f32, dk(p.accent, 0.9));
            v.window_stroke = line;
            v.window_rounding = Rounding::same(10.0);
            v.clip_rect_margin = 4.0;
            v.widgets.noninteractive.bg_stroke = egui::Stroke::new(0.6_f32, dk(p.accent, 0.14));
            v.widgets.noninteractive.rounding = Rounding::same(8.0);
            v.widgets.inactive.bg_stroke = line;
            v.widgets.hovered.bg_stroke = hot;
            v.widgets.active.bg_stroke = hot;
            v.widgets.open.bg_stroke = line;
            for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.rounding = Rounding::same(8.0);
                w.expansion = 0.0; // no growing on hover, so the outline is never cut off
            }
            v.widgets.inactive.weak_bg_fill = p.bg;
            v.widgets.inactive.bg_fill = p.bg;
            v.widgets.hovered.weak_bg_fill = dk(p.accent, 0.14);
            v.widgets.active.weak_bg_fill = dk(p.accent, 0.28);
            v.selection.bg_fill = dk(p.accent, 0.55);
            v.selection.stroke = egui::Stroke::new(1.0_f32, p.cream);
        }
        ctx.set_visuals(v);
        let mut st = (*ctx.style()).clone();
        if self.cfg.compact {
            st.spacing.item_spacing = egui::vec2(6.0, 4.0);
            st.spacing.button_padding = egui::vec2(8.0, 4.0);
            st.spacing.interact_size.y = 28.0;
        } else {
            st.spacing.item_spacing = egui::vec2(8.0, 8.0);
            st.spacing.button_padding = egui::vec2(10.0, 7.0);
            st.spacing.interact_size.y = 34.0;
        }
        ctx.set_style(st);
    }
}

impl eframe::App for KryptxApp {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        crate::android_perm::touch_frame();
        if self.page == Page::Chat {
            // pinch with two fingers to change the text size
            let z = ctx.input(|i| i.zoom_delta());
            if (z - 1.0).abs() > 0.005 {
                self.cfg.font_size = (self.cfg.font_size * z).clamp(9.0, 28.0);
            }
        }
        // coming back after the UI was paused (app in background) re-locks when a PIN is set
        if !self.cfg.pin_hash.is_empty() && self.last_frame.elapsed() > std::time::Duration::from_secs(45) {
            self.locked = true;
            self.pin_entry.clear();
        }
        self.last_frame = std::time::Instant::now();
        if self.cfg.auto_update && std::time::Instant::now() >= self.next_check {
            self.next_check = std::time::Instant::now() + std::time::Duration::from_secs(6 * 3600);
            self.check_update(ctx, false);
        }
        // idle wake-ups: egui redraws only on input or when asked; nothing here needs more than a slow tick
        let idle_ms = if self.busy { 1000 } else if self.cfg.battery_saver { 20_000 } else { 5000 };
        ctx.request_repaint_after(std::time::Duration::from_millis(idle_ms));
        self.pump(ctx);
        self.watchdog(ctx);
        self.pal = Pal::of(&self.cfg.theme, &self.cfg.accent);
        self.apply_style(ctx);
        self.refresh_insets(ctx);
        let p = self.pal;
        let (top, bottom, kb) = self.inset;

        if !self.cfg.consent {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.add_space(top);
                ui.heading(RichText::new(format!("{{ ||| }}  Kryptx v{VERSION}")).color(p.accent));
                ui.separator();
                egui::ScrollArea::vertical().max_height(ui.available_height() - 80.0 - bottom).show(ui, |ui| {
                    ui.label(crate::legal::CONSENT);
                });
                ui.add_space(8.0);
                if ui.add(egui::Button::new("I understand and accept").fill(p.accent)).clicked() {
                    self.cfg.consent = true;
                }
            });
            self.autosave();
            return;
        }

        if self.locked && !self.cfg.pin_hash.is_empty() {
            self.lock_screen(ctx);
            self.autosave();
            return;
        }
        if let Some(t) = ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::new("kx_select_req"))) {
            self.sel_text = Some(t);
        }
        self.select_sheet(ctx);
        if let Some(f) = ctx.input(|i| i.raw.dropped_files.clone()).into_iter().find_map(|f| f.path) {
            self.open_file(f);
        }
        if !self.all_files && matches!(self.page, Page::Files | Page::Settings) {
            self.all_files = crate::android_perm::has_all_files_access();
            ctx.request_repaint_after(std::time::Duration::from_secs(3));
        }

        let wide = ctx.screen_rect().width() >= 720.0;
        let drawer_was_open = self.drawer;

        egui::TopBottomPanel::top("safe").exact_height(top).frame(egui::Frame::none().fill(p.panel)).show(ctx, |_| {});
        egui::TopBottomPanel::top("header").frame(egui::Frame::none().fill(p.panel).inner_margin(egui::Margin::symmetric(10.0, 6.0))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if !wide && ui.button(RichText::new("☰").size(18.0)).clicked() {
                    self.drawer = !self.drawer;
                }
                let title = if self.page == Page::Chat && !self.chat_title.is_empty() { crate::util::short(&self.chat_title, 26) } else { self.page.title().to_string() };
                ui.label(RichText::new(title).strong().size(17.0).color(p.accent));
                if self.page == Page::Chat && !self.x.ws_label.is_empty() {
                    ui.label(RichText::new(format!("· {}", self.x.ws_label)).small().color(p.gold));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.release.is_some() && ui.small_button(RichText::new("Update").color(p.green)).clicked() {
                        self.page = Page::Settings;
                    }
                    if self.page == Page::Chat || self.page == Page::Home {
                        let d = self.usage.day(&crate::usage::today());
                        let lim = self.cfg.lim_day_tokens;
                        let (txt, col) = if lim > 0 {
                            let f = d.tokens() as f64 / lim as f64;
                            (format!("{}/{}", crate::usage::human(d.tokens()), crate::usage::human(lim)), if f >= 1.0 { p.red } else if f >= 0.8 { p.gold } else { p.dim })
                        } else {
                            (format!("{} today", crate::usage::human(d.tokens())), p.dim)
                        };
                        if ui.add(egui::Label::new(RichText::new(txt).small().color(col)).sense(egui::Sense::click())).clicked() {
                            self.page = Page::Usage;
                        }
                    }
                    if let Some(f) = &self.file {
                        let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let more = if self.extra.is_empty() { String::new() } else { format!(" +{}", self.extra.len()) };
                        ui.label(RichText::new(format!("{}{more}", crate::util::short(&name, 16))).small().color(p.gold));
                    }
                });
            });
        });

        let mut submit = false;
        if self.page == Page::Chat {
            egui::TopBottomPanel::bottom("input")
                .frame(egui::Frame::none().fill(p.panel).inner_margin(egui::Margin { left: 10.0, right: 10.0, top: 6.0, bottom: bottom + kb }))
                .show(ctx, |ui| {
                    if self.sel_mode {
                        self.selection_bar(ui);
                    } else {
                        self.attach_chips(ui);
                        submit = self.input_bar(ui);
                    }
                });
        } else {
            egui::TopBottomPanel::bottom("pad").exact_height(bottom).frame(egui::Frame::none().fill(p.bg)).show(ctx, |_| {});
        }
        if self.x.resend {
            self.x.resend = false;
            submit = true;
        }
        if let Some(n) = self.x.pending_macro.take() {
            if !self.busy {
                self.run_macro(ctx, &n);
            }
        }
        if submit {
            self.submit(ctx);
        }

        if wide {
            egui::SidePanel::left("drawer").exact_width(250.0).resizable(false).frame(egui::Frame::none().fill(p.panel).inner_margin(egui::Margin::same(10.0))).show(ctx, |ui| self.drawer_ui(ui));
        } else if self.drawer && drawer_was_open {
            let sr = ctx.screen_rect();
            let w = (sr.width() * 0.8).min(300.0);
            let y0 = top;
            let area = egui::Area::new(egui::Id::new("drawer_overlay")).order(egui::Order::Foreground).fixed_pos(egui::pos2(0.0, y0)).show(ctx, |ui| {
                egui::Frame::none().fill(p.panel).inner_margin(egui::Margin::same(10.0)).shadow(egui::epaint::Shadow { offset: egui::vec2(4.0, 0.0), blur: 16.0, spread: 0.0, color: Color32::from_black_alpha(160) }).show(ui, |ui| {
                    ui.set_width(w - 20.0);
                    ui.set_min_height(sr.height() - y0 - bottom - 20.0);
                    self.drawer_ui(ui);
                });
            });
            let clicked = ctx.input(|i| i.pointer.any_click());
            if clicked {
                if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                    if !area.response.rect.contains(pos) {
                        self.drawer = false;
                    }
                }
            }
        }

        egui::CentralPanel::default().frame(egui::Frame::none().fill(p.bg).inner_margin(egui::Margin::symmetric(12.0, 8.0))).show(ctx, |ui| match self.page {
            Page::Chat => self.render_chat(ui),
            Page::Home => self.page_home(ui, ctx),
            Page::Chats => self.page_chats(ui),
            Page::Files => self.page_files(ui),
            Page::Outputs => self.page_outputs(ui),
            Page::Compare => self.page_compare(ui),
            Page::Usage => self.page_usage(ui),
            Page::Prompts => self.page_prompts(ui),
            Page::Tools => self.page_tools(ui),
            Page::Settings => self.page_settings(ui, ctx),
            Page::Terms => self.page_terms(ui),
            Page::Help => self.page_help(ui),
            Page::About => self.page_about(ui),
            Page::Notes => self.page_notes(ui),
            Page::Scripts => self.page_scripts(ui),
            Page::Viewer => self.page_viewer(ui),
            Page::Skills => self.page_skills(ui),
            Page::Projects => self.page_projects(ui),
        });
        self.autosave();
    }
}

impl KryptxApp {
    fn autosave(&mut self) {
        if self.cfg != self.saved_cfg {
            self.cfg.save();
            self.saved_cfg = self.cfg.clone();
        }
    }
}
