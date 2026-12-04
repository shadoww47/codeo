//! v1.8 pages: code viewer, chat notes, Termux scripts / inbox, file actions and task presets.

use super::{copy, field, Kind, KryptxApp, Page};
use crate::{ai_bridge, chats, config, devsh, net, skills, syntax, updater};
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, RichText};
use std::path::{Path, PathBuf};

/// One-tap tasks for the agent (name, prompt).
pub const PRESETS: &[(&str, &str)] = &[
    ("Full Lua pipeline", "Run the full pipeline on the attached file: kryptx full <file>. Then summarize what the script does, name the obfuscator, and give the cleaned code."),
    ("Decrypt + explain", "Decrypt or deobfuscate the attached Lua completely, then explain what it does in plain language and list every URL, key and webhook it uses."),
    ("Hidden strings", "Use kryptx lstrings on the attached file and list every decoded string that looks important (URLs, keys, commands)."),
    ("APK overview", "Analyse the attached APK: kryptx manifest, then kryptx apk. List risky permissions, exported components, native libs and suspicious code."),
    ("Find secrets", "Run kryptx secrets on the attached file and tell me which findings are real secrets and which are noise."),
    ("Explain a function", "Find the main function or entry point in the attached file and explain it line by line."),
    ("Make it readable", "Beautify the attached Lua, rename obvious variables where you can prove what they are, and save the result as a file."),
    ("Compare two files", "Compare the two attached files and explain the differences that matter."),
];

pub const SCRIPT_SEEDS: &[(&str, &str)] = &[
    ("setup-storage", "termux-setup-storage"),
    ("update-packages", "pkg update -y && pkg upgrade -y"),
    ("list-kryptx-output", "ls -l ~/storage/downloads/kryptx_out"),
    ("share-to-kryptx", "mkdir -p ~/kryptx-share /sdcard/Kryptx/inbox && cp -r ~/kryptx-share/. /sdcard/Kryptx/inbox/ && echo copied to Kryptx inbox"),
];

pub const INBOX: &str = "/sdcard/Kryptx/inbox";

#[derive(Default)]
pub struct Extras {
    pub v_path: Option<PathBuf>,
    pub v_title: String,
    pub v_lines: Vec<String>,
    pub v_from: usize,
    pub v_find: String,
    pub v_goto: String,
    pub v_msg: String,
    pub n_text: String,
    pub n_for: String,
    pub s_name: String,
    pub s_body: String,
    pub s_msg: String,
    pub del: Option<PathBuf>,
    pub files_msg: String,
    pub upd_busy: bool,
    pub upd_done: u64,
    pub upd_total: u64,
    pub upd_msg: String,
    pub upd_path: Option<PathBuf>,
    pub upd_install_after: bool,
    pub sk_url: String,
    pub sk_name: String,
    pub sk_desc: String,
    pub sk_body: String,
    pub sk_msg: String,
    pub mc_name: String,
    pub mc_body: String,
    pub tok_chat: String,
    pub tok_total: u64,
    pub jump_bottom: bool,
    pub resend: bool,
    pub pending_macro: Option<String>,
    pub pj: Vec<crate::projects::Project>,
    pub pj_loaded: bool,
    pub pj_sel: Option<usize>,
    pub pj_active: Option<usize>,
    pub pj_name: String,
    pub pj_msg: String,
    pub access: Vec<(String, bool, String)>,
    pub out_files: Vec<PathBuf>,
    pub run_t0: Option<std::time::SystemTime>,
    pub ws_label: String,
    pub paste_req: bool,
    pub mdl: Vec<crate::profiles::Profile>,
    pub mdl_loaded: bool,
    pub mdl_path: String,
    pub mdl_msg: String,
    pub tx_msg: String,
    pub tx_busy: bool,
    pub fl_cache: Option<(PathBuf, std::time::Instant, Result<Vec<crate::tools::Entry>, String>)>,
}

/// Messages from the update download thread.
pub enum UpdEvt {
    Progress(u64, u64),
    Done(Result<PathBuf, String>),
}

static UPD_CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn scripts_dir() -> PathBuf {
    let d = config::data_dir().join("scripts");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn hex_lines(data: &[u8]) -> Vec<String> {
    data.chunks(16)
        .enumerate()
        .take(150_000)
        .map(|(i, c)| {
            let hex: String = c.iter().map(|b| format!("{b:02x} ")).collect();
            let asc: String = c.iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '.' }).collect();
            format!("{:08x}  {:<48} {asc}", i * 16, hex)
        })
        .collect()
}

impl KryptxApp {
    /// Open a file in the viewer (text with colours, or a hex dump for binary files).
    pub(crate) fn view_file(&mut self, p: PathBuf) {
        use std::io::Read;
        let mut data = Vec::new();
        match std::fs::File::open(&p).and_then(|f| f.take(4 << 20).read_to_end(&mut data)) {
            Ok(_) => {}
            Err(e) => {
                self.push(Kind::Error, &format!("! {}: {e}", p.display()));
                return;
            }
        }
        let binary = data.iter().take(4096).any(|&b| b == 0);
        self.x.v_lines = if binary { hex_lines(&data) } else { String::from_utf8_lossy(&data).lines().take(200_000).map(|l| l.to_string()).collect() };
        self.x.v_title = format!("{}{}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), if binary { "  (hex)" } else { "" });
        self.x.v_path = Some(p);
        self.x.v_from = 0;
        self.x.v_msg.clear();
        self.page = Page::Viewer;
    }

    /// Show plain text (for example the audit log) in the viewer.
    pub(crate) fn view_text(&mut self, title: &str, text: &str) {
        self.x.v_lines = text.lines().map(|l| l.to_string()).collect();
        self.x.v_title = title.to_string();
        self.x.v_path = None;
        self.x.v_from = 0;
        self.x.v_msg.clear();
        self.page = Page::Viewer;
    }

    pub(super) fn page_viewer(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let ctx = ui.ctx().clone();
        ui.label(RichText::new(&self.x.v_title).strong().color(p.accent));
        let total = self.x.v_lines.len();
        ui.label(RichText::new(format!("{total} lines")).small().color(p.dim));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Prev").clicked() {
                self.x.v_from = self.x.v_from.saturating_sub(300);
            }
            if ui.button("Next").clicked() && self.x.v_from + 300 < total {
                self.x.v_from += 300;
            }
            if ui.button("Top").clicked() {
                self.x.v_from = 0;
            }
            if ui.button("Copy page").clicked() {
                let to = (self.x.v_from + 300).min(total);
                copy(&ctx, self.x.v_lines[self.x.v_from.min(to)..to].join("\n"));
            }
            if let Some(path) = self.x.v_path.clone() {
                if ui.button("Attach").clicked() {
                    self.open_file(path);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.x.v_find).hint_text("find").desired_width(120.0));
            if ui.button("Find").clicked() && !self.x.v_find.is_empty() {
                let q = self.x.v_find.to_lowercase();
                let start = self.x.v_from + 1;
                match (start..total).chain(0..start.min(total)).find(|&i| self.x.v_lines[i].to_lowercase().contains(&q)) {
                    Some(i) => {
                        self.x.v_from = i.saturating_sub(2);
                        self.x.v_msg = format!("found on line {}", i + 1);
                    }
                    None => self.x.v_msg = "not found".into(),
                }
            }
            ui.add(egui::TextEdit::singleline(&mut self.x.v_goto).hint_text("line").desired_width(50.0));
            if ui.button("Go").clicked() {
                if let Ok(n) = self.x.v_goto.trim().parse::<usize>() {
                    self.x.v_from = n.saturating_sub(1).min(total.saturating_sub(1));
                }
            }
        });
        if !self.x.v_msg.is_empty() {
            ui.label(RichText::new(&self.x.v_msg).small().color(p.gold));
        }
        let lang = self.x.v_path.as_ref().map(|p| syntax::Lang::from_path(&p.display().to_string())).unwrap_or(syntax::Lang::Plain);
        let font = FontId::monospace(12.0);
        let to = (self.x.v_from + 300).min(total);
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            for i in self.x.v_from..to {
                let mut job = LayoutJob::default();
                job.append(&format!("{:>5} ", i + 1), 0.0, TextFormat { font_id: font.clone(), color: p.dim, ..Default::default() });
                for (t, k) in syntax::spans(&self.x.v_lines[i], lang) {
                    let color = match k {
                        syntax::Class::Keyword => p.accent,
                        syntax::Class::Str => p.green,
                        syntax::Class::Comment => p.dim,
                        syntax::Class::Num => p.gold,
                        syntax::Class::Ident2 => Color32::from_rgb(0x8F, 0xB8, 0xFF),
                        syntax::Class::Plain => p.cream,
                    };
                    job.append(&t, 0.0, TextFormat { font_id: font.clone(), color, ..Default::default() });
                }
                ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend));
            }
        });
    }

    // ---------------- Notes ----------------
    pub(super) fn page_notes(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let ctx = ui.ctx().clone();
        let path = ai_bridge::notes_path(&chats::session_path(&self.chat_id));
        if self.x.n_for != self.chat_id {
            self.x.n_text = std::fs::read_to_string(&path).unwrap_or_default();
            self.x.n_for = self.chat_id.clone();
        }
        ui.label(RichText::new("Notes for this chat").strong().size(17.0).color(p.accent));
        ui.label(RichText::new("The AI saves findings here (keys, algorithms, TODOs) with its note action, and reads them again on every turn. You can edit them too.").size(12.0).color(p.dim));
        let r = ui.add(egui::TextEdit::multiline(&mut self.x.n_text).desired_rows(14).desired_width(f32::INFINITY).font(FontId::monospace(13.0)).hint_text("- key is 0x5a\n- loader uses RC4"));
        if r.changed() {
            let _ = std::fs::write(&path, &self.x.n_text);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Paste").clicked() {
                if let Some(t) = crate::android_perm::clipboard_text() {
                    self.x.n_text.push_str(&t);
                    let _ = std::fs::write(&path, &self.x.n_text);
                }
            }
            if ui.button("Copy").clicked() {
                copy(&ctx, self.x.n_text.clone());
            }
            if ui.button("Clear").clicked() {
                self.x.n_text.clear();
                let _ = std::fs::remove_file(&path);
            }
            if ui.button("Ask AI to use them").clicked() {
                self.input = "Read my notes for this chat and continue the analysis using them.".into();
                self.page = Page::Chat;
            }
        });
    }

    // ---------------- Termux scripts + inbox ----------------
    pub(super) fn page_scripts(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let dir = scripts_dir();
        if std::fs::read_dir(&dir).map(|d| d.count() == 0).unwrap_or(true) {
            for (n, b) in SCRIPT_SEEDS {
                let _ = std::fs::write(dir.join(format!("{n}.sh")), b);
            }
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new("Termux scripts").strong().size(17.0).color(p.accent));
            ui.label(RichText::new("Saved commands that run inside Termux with one tap. One-time setup in Termux: echo 'allow-external-apps=true' >> ~/.termux/termux.properties, then restart Termux.").size(12.0).color(p.dim));
            let mut names: Vec<String> = std::fs::read_dir(&dir).map(|d| d.flatten().filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".sh")).map(|n| n.to_string())).collect()).unwrap_or_default();
            names.sort();
            let mut run: Option<String> = None;
            let mut edit: Option<String> = None;
            let mut del: Option<String> = None;
            for n in &names {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(n).monospace());
                    if ui.add(egui::Button::new("Run").fill(p.accent)).clicked() {
                        run = Some(n.clone());
                    }
                    if ui.button("Edit").clicked() {
                        edit = Some(n.clone());
                    }
                    if ui.button("Delete").clicked() {
                        del = Some(n.clone());
                    }
                });
            }
            if let Some(n) = run {
                let body = std::fs::read_to_string(dir.join(format!("{n}.sh"))).unwrap_or_default();
                self.x.s_msg = if devsh::termux_run(&body) { format!("sent '{n}' to Termux") } else { "! could not reach Termux (see the setup line above)".into() };
            }
            if let Some(n) = edit {
                self.x.s_body = std::fs::read_to_string(dir.join(format!("{n}.sh"))).unwrap_or_default();
                self.x.s_name = n;
            }
            if let Some(n) = del {
                let _ = std::fs::remove_file(dir.join(format!("{n}.sh")));
            }
            ui.separator();
            field(ui, &mut self.x.s_name, "name (letters, digits, - _)", false, 1, true);
            field(ui, &mut self.x.s_body, "command(s) to run in Termux", false, 4, true);
            if ui.button("Save script").clicked() {
                let clean: String = self.x.s_name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
                if clean.is_empty() || self.x.s_body.trim().is_empty() {
                    self.x.s_msg = "! give it a name and a command".into();
                } else {
                    let _ = std::fs::write(dir.join(format!("{clean}.sh")), &self.x.s_body);
                    self.x.s_msg = format!("saved {clean}");
                }
            }
            ui.separator();
            ui.label(RichText::new("Pull files from Termux").strong().color(p.gold));
            ui.label(RichText::new(format!("Termux's home is private, so files go through shared storage: put files in ~/kryptx-share in Termux, run the 'share-to-kryptx' script (it copies them to {INBOX}), then tap Import.")).size(12.0).color(p.dim));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Run share-to-kryptx").clicked() {
                    let body = std::fs::read_to_string(dir.join("share-to-kryptx.sh")).unwrap_or_else(|_| SCRIPT_SEEDS[3].1.to_string());
                    self.x.s_msg = if devsh::termux_run(&body) { "copy started in Termux - wait a few seconds, then Import".into() } else { "! could not reach Termux".into() };
                }
                if ui.add(egui::Button::new("Import inbox").fill(p.accent)).clicked() {
                    let n = self.import_inbox();
                    self.x.s_msg = if n == 0 { format!("nothing in {INBOX} yet (needs All files access)") } else { format!("imported {n} file(s) and attached them") };
                }
                if ui.button("Open Termux").clicked() {
                    crate::android_perm::open_package("com.termux");
                }
            });
            if !self.x.s_msg.is_empty() {
                ui.label(RichText::new(&self.x.s_msg).color(p.gold));
            }
        });
    }

    /// Copy everything from the Termux inbox into the sandbox and attach it.
    pub(crate) fn import_inbox(&mut self) -> usize {
        let dest = config::sandbox_dir().join("inputs");
        let _ = std::fs::create_dir_all(&dest);
        let mut got = Vec::new();
        if let Ok(rd) = std::fs::read_dir(INBOX) {
            for e in rd.flatten() {
                let src = e.path();
                if src.is_file() {
                    let to = dest.join(e.file_name());
                    if std::fs::copy(&src, &to).is_ok() {
                        got.push(to);
                    }
                }
            }
        }
        let n = got.len();
        for g in got {
            self.add_file(g);
        }
        n
    }

    /// Per-file actions from the Files page ("More" menu). `c` copy path, `t` copy into Termux home, `d` delete.
    pub(crate) fn file_action(&mut self, ctx: &egui::Context, act: char, path: &Path) {
        match act {
            'v' => self.view_file(path.to_path_buf()),
            'c' => {
                copy(ctx, path.display().to_string());
                self.x.files_msg = "path copied".into();
            }
            't' => {
                let cmd = format!("cp {} ~/ && echo copied", devsh::q(&path.display().to_string()));
                self.x.files_msg = if devsh::termux_run(&cmd) { "copied to Termux home (needs Termux storage permission)".into() } else { "! could not reach Termux".into() };
            }
            'd' => self.x.del = Some(path.to_path_buf()),
            _ => {}
        }
    }

    /// Confirmation bar for a pending delete; call at the top of the Files page.
    pub(crate) fn delete_bar(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        if let Some(d) = self.x.del.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("Delete {}?", d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())).color(p.red));
                if ui.add(egui::Button::new("Delete").fill(p.red)).clicked() {
                    self.x.files_msg = match std::fs::remove_file(&d) {
                        Ok(_) => "deleted".into(),
                        Err(e) => format!("! {e}"),
                    };
                    self.x.del = None;
                }
                if ui.button("Cancel").clicked() {
                    self.x.del = None;
                }
            });
        }
        if !self.x.files_msg.is_empty() {
            ui.label(RichText::new(&self.x.files_msg).small().color(p.gold));
        }
    }

    /// Audit log of everything the AI agent ran (newest last).
    pub(crate) fn show_audit(&mut self) {
        let text = std::fs::read_to_string(config::audit_path()).unwrap_or_default();
        let mut lines: Vec<String> = Vec::new();
        for l in text.lines().rev().take(400).collect::<Vec<_>>().into_iter().rev() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(l) {
                lines.push(format!("{} {} {} {} {}", v["t"].as_str().unwrap_or(""), if v["ok"].as_bool().unwrap_or(true) { "ok " } else { "ERR" }, v["action"].as_str().unwrap_or(""), v["what"].as_str().unwrap_or(""), v["result"].as_str().unwrap_or("")));
            }
        }
        let body = if lines.is_empty() { "No AI actions logged yet.".to_string() } else { lines.join("\n") };
        self.view_text("AI action log", &body);
    }
}

// ---------------------------------------------------------------- in-app update
impl KryptxApp {
    /// Download the new APK, verify it, then (for a manual update) hand it to the Android installer.
    pub(crate) fn start_update(&mut self, ctx: &egui::Context, install_after: bool) {
        if self.x.upd_busy {
            return;
        }
        let Some(rel) = self.release.clone() else { return };
        let Some(url) = rel.apk.clone() else {
            self.x.upd_msg = "This release has no APK file attached - opening the download page.".into();
            self.open_download();
            return;
        };
        if !crate::android_perm::can_install_packages() {
            self.x.upd_msg = "Android must allow Kryptx to install apps. Switch on \"Allow from this source\" in the screen that just opened, press Back, then tap Update again.".into();
            crate::android_perm::open_install_permission();
            return;
        }
        let dir = config::data_dir().join("updates");
        let _ = std::fs::create_dir_all(&dir);
        let dest = dir.join(updater::apk_name(&rel.tag));
        self.x.upd_busy = true;
        self.x.upd_done = 0;
        self.x.upd_total = 0;
        self.x.upd_path = None;
        self.x.upd_install_after = install_after;
        self.x.upd_msg = "Downloading…".into();
        UPD_CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        let sha = rel.sha256.clone();
        std::thread::spawn(move || {
            let res = (|| -> Result<PathBuf, String> {
                let (tx2, ctx2) = (tx.clone(), ctx.clone());
                net::download_to(
                    &url,
                    &dest,
                    &move |d, t| {
                        let _ = tx2.send(super::Msg::Upd(UpdEvt::Progress(d, t)));
                        ctx2.request_repaint();
                    },
                    &UPD_CANCEL,
                )?;
                let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
                let mut head = [0u8; 4];
                if let Ok(mut f) = std::fs::File::open(&dest) {
                    use std::io::Read;
                    let _ = f.read(&mut head);
                }
                updater::looks_like_apk(&head, size).inspect_err(|_| {
                    let _ = std::fs::remove_file(&dest);
                })?;
                let path = dest.display().to_string();
                if let Some(want) = sha {
                    let got = crate::android_perm::file_sha256(&path).unwrap_or_default();
                    if got != want {
                        let _ = std::fs::remove_file(&dest);
                        return Err("the download does not match the checksum GitHub published - discarded".into());
                    }
                }
                // read the version out of the downloaded APK itself, so a stale or mislabeled file is caught before Android sees it
                let (apk_name_v, apk_code) = apk_version(&dest).ok_or_else(|| {
                    let _ = std::fs::remove_file(&dest);
                    "the downloaded file is not a readable Kryptx APK - discarded".to_string()
                })?;
                if !net::is_newer(&apk_name_v, super::VERSION) {
                    let _ = std::fs::remove_file(&dest);
                    return Err(format!("the file on GitHub is version {apk_name_v} (code {apk_code}), which is not newer than the installed {} - nothing to install. The release was probably built from old files.", super::VERSION));
                }
                if let (Some(a), Some(b)) = (crate::android_perm::archive_signer_sha256(&path), crate::android_perm::signer_sha256()) {
                    if a != b {
                        let _ = std::fs::remove_file(&dest);
                        return Err("the new APK is signed with a different key than this app - Android would refuse it. Install it manually from GitHub (uninstalling first loses app data).".into());
                    }
                }
                Ok(dest.clone())
            })();
            let _ = tx.send(super::Msg::Upd(UpdEvt::Done(res)));
            ctx.request_repaint();
        });
    }

    pub(crate) fn cancel_update(&mut self) {
        UPD_CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub(crate) fn on_upd(&mut self, ctx: &egui::Context, e: UpdEvt) {
        match e {
            UpdEvt::Progress(d, t) => {
                self.x.upd_done = d;
                self.x.upd_total = t;
                self.x.upd_msg = format!("Downloading {}", updater::progress_text(d, t));
            }
            UpdEvt::Done(Ok(p)) => {
                self.x.upd_busy = false;
                self.x.upd_path = Some(p.clone());
                self.x.upd_msg = "Downloaded and verified.".into();
                if self.x.upd_install_after {
                    self.install_update();
                } else if self.cfg.notify {
                    crate::android_perm::notify("Kryptx update ready", "Open Kryptx and tap Install update.");
                }
            }
            UpdEvt::Done(Err(e)) => {
                self.x.upd_busy = false;
                self.x.upd_msg = if e == "cancelled" { "Update cancelled.".into() } else { format!("! {e}") };
            }
        }
        ctx.request_repaint();
    }

    pub(crate) fn install_update(&mut self) {
        let Some(p) = self.x.upd_path.clone() else { return };
        self.cfg.update_expect = apk_version(&p).map(|v| v.0).unwrap_or_default();
        self.persist();
        self.x.upd_msg = if crate::android_perm::install_apk(&p.display().to_string()) {
            "Android's installer is open: tap Update. The old version is replaced and your data is kept.".into()
        } else {
            "! could not open the installer. Use \"Open download page\" instead.".into()
        };
    }

    /// After an in-app update: tell the user whether Android really installed the new version.
    pub(crate) fn check_update_result(&mut self) {
        let want = std::mem::take(&mut self.cfg.update_expect);
        if want.is_empty() {
            return;
        }
        if net::is_newer(super::VERSION, &want) || super::VERSION == want {
            self.push(Kind::Info, &format!("Updated to v{}.", super::VERSION));
        } else {
            self.push(Kind::Error, &format!("! The last update to v{want} did not install: Kryptx is still v{}. Android keeps the old app when the new APK is signed with a different key (or the installer was cancelled). Export a backup in Settings, uninstall Kryptx once, install the new APK, then restore. After that, updates install normally.", super::VERSION));
        }
        self.persist();
    }

    /// Remove leftover update files once after a successful update (and stale ones any time).
    pub(crate) fn cleanup_updates(&mut self) {
        self.check_update_result();
        let dir = config::data_dir().join("updates");
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if n.ends_with(".part") || updater::is_stale(&n, super::VERSION) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        if self.cfg.last_version != super::VERSION {
            if !self.cfg.last_version.is_empty() {
                crate::android_perm::delete_media_apks();
                if let Ok(rd) = std::fs::read_dir("/sdcard/Download") {
                    for e in rd.flatten() {
                        let n = e.file_name().to_string_lossy().into_owned();
                        if updater::is_stale(&n, super::VERSION) {
                            let _ = std::fs::remove_file(e.path());
                        }
                    }
                }
            }
            self.cfg.last_version = super::VERSION.to_string();
            self.persist();
        }
    }

    /// Update card used on Home and in Settings.
    pub(crate) fn update_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        let Some(r) = self.release.clone() else { return };
        ui.label(RichText::new(format!("Update {} is available", r.tag)).strong().color(p.green));
        if self.x.upd_busy {
            let frac = if self.x.upd_total > 0 { self.x.upd_done as f32 / self.x.upd_total as f32 } else { 0.0 };
            ui.add(egui::ProgressBar::new(frac).show_percentage());
            ui.label(RichText::new(&self.x.upd_msg).small().color(p.dim));
            if ui.button("Cancel").clicked() {
                self.cancel_update();
            }
            return;
        }
        if !self.x.upd_msg.is_empty() {
            ui.label(RichText::new(&self.x.upd_msg).small().color(if self.x.upd_msg.starts_with('!') { p.red } else { p.gold }));
        }
        ui.horizontal_wrapped(|ui| {
            if self.x.upd_path.is_some() {
                if ui.add(egui::Button::new("Install update").fill(p.green)).clicked() {
                    self.install_update();
                }
            } else if ui.add(egui::Button::new("Update now").fill(p.green)).clicked() {
                self.start_update(ctx, true);
            }
            if ui.button("Open download page").clicked() {
                self.open_download();
            }
        });
        if !crate::android_perm::can_install_packages() {
            ui.label(RichText::new("Needs the \"install unknown apps\" permission - Update now opens that screen.").small().color(p.dim));
        }
    }
}

// ---------------------------------------------------------------- skills, macros, plan mode
impl KryptxApp {
    fn skills_dir() -> PathBuf {
        config::data_dir().join("skills")
    }

    pub(super) fn page_skills(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        let all = skills::all(&Self::skills_dir());
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new("AI skills").strong().size(17.0).color(p.accent));
            ui.label(RichText::new("Skills are expert playbooks (SKILL.md). The AI sees each name and description and loads the one that matches your task. Pinned skills are always in the prompt. Turn a skill off to hide it.").size(12.0).color(p.dim));
            let mut view: Option<String> = None;
            let mut delete: Option<String> = None;
            let mut changed = false;
            for sk in &all {
                egui::Frame::none().fill(p.card).stroke(super::ol(p)).rounding(8.0).inner_margin(8.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let mut on = !self.cfg.skills_off.contains(&sk.name);
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut on, "").changed() {
                            self.cfg.skills_off.retain(|n| *n != sk.name);
                            if !on {
                                self.cfg.skills_off.push(sk.name.clone());
                            }
                            changed = true;
                        }
                        ui.label(RichText::new(&sk.name).strong().color(p.cream));
                        if sk.builtin {
                            ui.label(RichText::new("built-in").small().color(p.dim));
                        }
                    });
                    ui.label(RichText::new(&sk.description).small().color(p.dim));
                    ui.horizontal_wrapped(|ui| {
                        let pinned = self.cfg.skills_pin.contains(&sk.name);
                        if ui.button(if pinned { "Pinned" } else { "Pin" }).clicked() {
                            self.cfg.skills_pin.retain(|n| *n != sk.name);
                            if !pinned {
                                self.cfg.skills_pin.push(sk.name.clone());
                            }
                            changed = true;
                        }
                        if ui.button("View").clicked() {
                            view = Some(sk.name.clone());
                        }
                        if ui.button("Edit copy").clicked() {
                            self.x.sk_name = sk.name.clone();
                            self.x.sk_desc = sk.description.clone();
                            self.x.sk_body = sk.body.clone();
                        }
                        if !sk.builtin && ui.button("Delete").clicked() {
                            delete = Some(sk.name.clone());
                        }
                    });
                });
            }
            if changed {
                self.persist();
            }
            if let Some(n) = view {
                if let Some(sk) = all.iter().find(|s| s.name == n) {
                    let body = format!("{}\n\n{}", sk.description, sk.body);
                    self.view_text(&format!("skill: {}", sk.name), &body);
                }
            }
            if let Some(n) = delete {
                skills::delete_user(&Self::skills_dir(), &n);
            }
            ui.separator();
            ui.label(RichText::new("Import from GitHub / URL").strong().color(p.gold));
            field(ui, &mut self.x.sk_url, "link to a SKILL.md (github.com/.../blob/... or raw URL)", false, 1, true);
            if ui.button("Import").clicked() {
                let url = skills::raw_url(&self.x.sk_url);
                if url.starts_with("http") {
                    self.x.sk_msg = "Importing…".into();
                    let (tx, ctx) = (self.tx.clone(), ui.ctx().clone());
                    std::thread::spawn(move || {
                        let r = net::fetch_text(&url).map(|t| (url.rsplit('/').nth(1).unwrap_or("skill").to_string(), t));
                        let _ = tx.send(super::Msg::SkillImport(r));
                        ctx.request_repaint();
                    });
                } else {
                    self.x.sk_msg = "! paste a full https link".into();
                }
            }
            ui.separator();
            ui.label(RichText::new("Create or edit a skill").strong().color(p.gold));
            field(ui, &mut self.x.sk_name, "name (letters, digits, -)", false, 1, true);
            field(ui, &mut self.x.sk_desc, "one line: when should the AI use it?", false, 1, true);
            field(ui, &mut self.x.sk_body, "instructions (Markdown): steps, rules, what to report", false, 8, true);
            if ui.add(egui::Button::new("Save skill").fill(p.accent)).clicked() {
                let name = skills::slug(&self.x.sk_name);
                if name.is_empty() || self.x.sk_body.trim().is_empty() {
                    self.x.sk_msg = "! needs a name and instructions".into();
                } else {
                    let desc = if self.x.sk_desc.trim().is_empty() { crate::util::short(self.x.sk_body.lines().next().unwrap_or(""), 100) } else { self.x.sk_desc.trim().to_string() };
                    let sk = skills::Skill { name: name.clone(), description: desc, body: self.x.sk_body.trim().to_string(), builtin: false };
                    self.x.sk_msg = match skills::save_user(&Self::skills_dir(), &sk) {
                        Ok(_) => format!("saved {name}"),
                        Err(e) => format!("! {e}"),
                    };
                }
            }
            if !self.x.sk_msg.is_empty() {
                ui.label(RichText::new(&self.x.sk_msg).color(p.gold));
            }
            ui.separator();
            ui.label(RichText::new("Macros (your own slash commands)").strong().color(p.gold));
            ui.label(RichText::new("Run with /macro name or just /name. Lines starting with / are commands; other lines are joined into one AI prompt at the end.").size(12.0).color(p.dim));
            let mut run: Option<String> = None;
            let mut del: Option<usize> = None;
            for (i, (n, body)) in self.cfg.macros.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("/{n}")).monospace());
                    if ui.button("Run").clicked() {
                        run = Some(n.clone());
                    }
                    if ui.button("Edit").clicked() {
                        self.x.mc_name = n.clone();
                        self.x.mc_body = body.clone();
                    }
                    if ui.button("Delete").clicked() {
                        del = Some(i);
                    }
                });
            }
            if let Some(i) = del {
                self.cfg.macros.remove(i);
                self.persist();
            }
            field(ui, &mut self.x.mc_name, "macro name", false, 1, true);
            field(ui, &mut self.x.mc_body, "/secrets\n/lstrings\nSummarize what you found.", false, 4, true);
            if ui.button("Save macro").clicked() {
                let n = skills::slug(&self.x.mc_name);
                if !n.is_empty() && !self.x.mc_body.trim().is_empty() {
                    self.cfg.macros.retain(|(m, _)| *m != n);
                    self.cfg.macros.push((n, self.x.mc_body.trim().to_string()));
                    self.persist();
                    self.x.mc_name.clear();
                    self.x.mc_body.clear();
                }
            }
            if let Some(n) = run {
                self.page = Page::Chat;
                self.x.pending_macro = Some(n);
            }
            ui.add_space(20.0);
        });
    }

    pub(crate) fn on_skill_import(&mut self, r: Result<(String, String), String>) {
        self.x.sk_msg = match r {
            Err(e) => format!("! {e}"),
            Ok((fallback, text)) => match skills::parse(&text, &fallback, false) {
                Some(sk) => match skills::save_user(&Self::skills_dir(), &sk) {
                    Ok(_) => format!("imported {} - {}", sk.name, sk.description),
                    Err(e) => format!("! {e}"),
                },
                None => "! that file is not a valid SKILL.md (needs text, ideally with name/description frontmatter)".into(),
            },
        };
    }

    /// Run a user macro: slash lines execute in order, the remaining lines become one AI prompt.
    pub(crate) fn run_macro(&mut self, ctx: &egui::Context, name: &str) {
        let Some(body) = self.cfg.macros.iter().find(|(n, _)| n == name).map(|(_, b)| b.clone()) else {
            self.push(Kind::Error, &format!("! no macro named {name}"));
            return;
        };
        let mut prompt: Vec<&str> = Vec::new();
        for line in body.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if let Some(cmd) = line.strip_prefix('/') {
                if cmd.split_whitespace().next() == Some(name) {
                    continue; // a macro cannot call itself
                }
                self.push(Kind::User, line);
                self.slash(ctx, cmd);
            } else {
                prompt.push(line);
            }
        }
        if !prompt.is_empty() {
            let p = prompt.join("\n");
            self.push(Kind::User, &p);
            self.ask_ai(ctx, p);
        }
    }

    /// Approve / Reject bar while the agent waits in plan mode.
    pub(crate) fn plan_bar(&mut self, ui: &mut egui::Ui) {
        if !self.busy {
            return;
        }
        let dir = ai_bridge::plan_dir();
        if !dir.join("plan.pending").exists() {
            return;
        }
        let p = self.pal;
        egui::Frame::none().fill(p.card).stroke(egui::Stroke::new(1.0_f32, p.gold)).rounding(8.0).inner_margin(8.0).show(ui, |ui| {
            ui.label(RichText::new("The AI made a plan (above). Run it?").strong().color(p.gold));
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new("Approve").fill(p.green)).clicked() {
                    let _ = std::fs::write(dir.join("plan.decision"), "yes");
                }
                if ui.add(egui::Button::new("Reject").fill(p.red)).clicked() {
                    let _ = std::fs::write(dir.join("plan.decision"), "no");
                }
            });
        });
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
    }
}

// ---------------- v1.9.5: attachment chips, screenshots, projects ----------------
const IMG_EXT: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

fn is_image(p: &Path) -> bool {
    p.extension().map_or(false, |e| IMG_EXT.contains(&e.to_string_lossy().to_lowercase().as_str()))
}

fn projects_path() -> PathBuf {
    config::data_dir().join("projects.txt")
}

impl KryptxApp {
    /// Directory listing cached for 2 seconds so the Files page does not hit the disk every frame.
    pub(super) fn cached_list(&mut self, dir: &Path) -> Result<Vec<crate::tools::Entry>, String> {
        if let Some((d, t, r)) = &self.x.fl_cache {
            if d == dir && t.elapsed() < std::time::Duration::from_secs(2) {
                return r.clone();
            }
        }
        let r = crate::tools::list_dir(dir);
        self.x.fl_cache = Some((dir.to_path_buf(), std::time::Instant::now(), r.clone()));
        r
    }

    /// Newest screenshot on shared storage.
    fn newest_shot() -> Option<PathBuf> {
        let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
        for d in ["/sdcard/Pictures/Screenshots", "/sdcard/DCIM/Screenshots", "/storage/emulated/0/Pictures/Screenshots", "/storage/emulated/0/DCIM/Screenshots"] {
            let Ok(rd) = std::fs::read_dir(d) else { continue };
            for e in rd.flatten() {
                let path = e.path();
                if !is_image(&path) {
                    continue;
                }
                if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
                    if best.as_ref().map_or(true, |(bt, _)| t > *bt) {
                        best = Some((t, path));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    pub(crate) fn attach_latest_shot(&mut self) {
        match Self::newest_shot() {
            Some(p) if std::fs::metadata(&p).map(|m| m.len() <= 4 << 20).unwrap_or(false) => {
                if !self.cfg.api_key.is_empty() || matches!(self.cfg.provider.as_str(), "ollama" | "lmstudio" | "llamacpp" | "custom") {
                    self.add_file(p);
                    self.push(Kind::Info, "Screenshot attached. Use a vision-capable model (for example gpt-4o-mini or a llava model); other models ignore images.");
                } else {
                    self.add_file(p);
                }
            }
            Some(_) => self.push(Kind::Error, "! The newest screenshot is larger than 4 MB."),
            None => self.push(Kind::Error, "! No screenshot found in Pictures/Screenshots or DCIM/Screenshots (storage permission may be needed)."),
        }
    }

    fn detach_one(&mut self, p: &Path) {
        if self.file.as_deref() == Some(p) {
            self.file = if self.x_extra_is_empty() { None } else { Some(self.extra.remove(0)) };
        } else {
            self.extra.retain(|e| e != p);
        }
    }

    fn x_extra_is_empty(&self) -> bool {
        self.extra.is_empty()
    }

    /// Row of attached files with an x on each, shown above the input.
    pub(super) fn attach_chips(&mut self, ui: &mut egui::Ui) {
        let all = self.attached();
        if all.is_empty() {
            return;
        }
        let p = self.pal;
        let mut remove: Option<PathBuf> = None;
        let mut clear = false;
        super::scroll_row(ui, "kx_chips", |ui| {
            for f in &all {
                let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let tag = if is_image(f) { "[img] " } else { "" };
                egui::Frame::none().fill(p.card).stroke(super::ol(p)).rounding(10.0).inner_margin(egui::Margin::symmetric(8.0, 2.0)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{tag}{}", crate::util::short(&name, 18))).small().color(p.cream));
                        if ui.add(egui::Label::new(RichText::new("x").strong().color(p.red)).sense(egui::Sense::click())).clicked() {
                            remove = Some(f.clone());
                        }
                    });
                });
            }
            if all.len() > 1 && ui.small_button("Clear all").clicked() {
                clear = true;
            }
        });
        if clear {
            self.detach_all();
        } else if let Some(r) = remove {
            self.detach_one(&r);
        }
    }

    fn pj_load(&mut self) {
        if !self.x.pj_loaded {
            self.x.pj = crate::projects::parse(&std::fs::read_to_string(projects_path()).unwrap_or_default());
            self.x.pj_loaded = true;
        }
    }

    fn pj_save(&self) {
        let _ = crate::util::write_atomic(&projects_path(), crate::projects::serialize(&self.x.pj));
    }

    /// Prepend the active project's instructions and record the chat in it.
    pub(crate) fn project_prompt(&mut self, prompt: String) -> String {
        self.pj_load();
        let Some(i) = self.x.pj_active.filter(|i| *i < self.x.pj.len()) else { return prompt };
        let id = self.chat_id.clone();
        if !self.x.pj[i].chats.contains(&id) {
            self.x.pj[i].chats.push(id);
            self.pj_save();
        }
        format!("{}{}", crate::projects::preamble(&self.x.pj[i]), prompt)
    }

    pub(super) fn page_projects(&mut self, ui: &mut egui::Ui) {
        self.pj_load();
        let p = self.pal;
        let mut save = false;
        let mut open_file: Option<PathBuf> = None;
        let mut open_chat: Option<String> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new("Projects").strong().size(17.0).color(p.accent));
            ui.label(RichText::new("A project groups files and chats and adds standing instructions to every AI request while it is active.").size(12.0).color(p.dim));
            ui.horizontal(|ui| {
                field(ui, &mut self.x.pj_name, "new project name", false, 1, true);
                if ui.add(egui::Button::new("Create").fill(p.accent)).clicked() && !self.x.pj_name.trim().is_empty() {
                    self.x.pj.push(crate::projects::Project { name: self.x.pj_name.trim().to_string(), ..Default::default() });
                    self.x.pj_sel = Some(self.x.pj.len() - 1);
                    self.x.pj_name.clear();
                    save = true;
                }
            });
            if !self.x.pj_msg.is_empty() {
                ui.label(RichText::new(&self.x.pj_msg).small().color(p.gold));
            }
            ui.separator();
            let mut delete: Option<usize> = None;
            for i in 0..self.x.pj.len() {
                let active = self.x.pj_active == Some(i);
                let selected = self.x.pj_sel == Some(i);
                egui::Frame::none().fill(p.card).stroke(super::ol(p)).rounding(8.0).inner_margin(8.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&self.x.pj[i].name).strong().color(if active { p.green } else { p.cream }));
                        ui.label(RichText::new(format!("{} files · {} chats", self.x.pj[i].files.len(), self.x.pj[i].chats.len())).small().color(p.dim));
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(if active { "Active" } else { "Use" }).clicked() {
                            self.x.pj_active = if active { None } else { Some(i) };
                            self.x.pj_msg = if active { "No active project.".into() } else { format!("{} is active: its instructions go with every AI request.", self.x.pj[i].name) };
                        }
                        if ui.button(if selected { "Close" } else { "Open" }).clicked() {
                            self.x.pj_sel = if selected { None } else { Some(i) };
                        }
                        if ui.button("Delete").clicked() {
                            delete = Some(i);
                        }
                    });
                    if selected {
                        ui.label("Instructions");
                        if field(ui, &mut self.x.pj[i].instructions, "e.g. Always output cleaned Lua and list every URL.", false, 4, true).changed() {
                            save = true;
                        }
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Add attached files").clicked() {
                                for f in self.attached() {
                                    let s = f.display().to_string();
                                    if !self.x.pj[i].files.contains(&s) {
                                        self.x.pj[i].files.push(s);
                                    }
                                }
                                save = true;
                            }
                            if ui.button("Add this chat").clicked() {
                                let id = self.chat_id.clone();
                                if !self.x.pj[i].chats.contains(&id) {
                                    self.x.pj[i].chats.push(id);
                                }
                                save = true;
                            }
                        });
                        let mut rm_file: Option<usize> = None;
                        for (k, f) in self.x.pj[i].files.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let name = f.rsplit('/').next().unwrap_or(f);
                                if ui.link(name).clicked() {
                                    open_file = Some(PathBuf::from(f));
                                }
                                if ui.small_button("remove").clicked() {
                                    rm_file = Some(k);
                                }
                            });
                        }
                        if let Some(k) = rm_file {
                            self.x.pj[i].files.remove(k);
                            save = true;
                        }
                        let metas = chats::list();
                        for id in self.x.pj[i].chats.clone() {
                            let title = metas.iter().find(|m| m.id == id).map(|m| m.title.clone()).unwrap_or_else(|| "(deleted chat)".into());
                            if ui.link(format!("chat: {}", crate::util::short(&title, 40))).clicked() {
                                open_chat = Some(id);
                            }
                        }
                    }
                });
            }
            if let Some(i) = delete {
                self.x.pj.remove(i);
                self.x.pj_sel = None;
                self.x.pj_active = match self.x.pj_active {
                    Some(a) if a == i => None,
                    Some(a) if a > i => Some(a - 1),
                    o => o,
                };
                save = true;
            }
        });
        if save {
            self.pj_save();
        }
        if let Some(f) = open_file {
            self.add_file(f);
            self.page = Page::Chat;
        }
        if let Some(id) = open_chat {
            if self.load_chat(&id) {
                self.page = Page::Chat;
            }
        }
    }
}

// ---------------- v1.9.10: models & keys file ----------------
impl KryptxApp {
    fn mdl_load(&mut self) {
        if !self.x.mdl_loaded {
            self.x.mdl = crate::profiles::load();
            self.x.mdl_loaded = true;
        }
    }

    /// Imports a models file (JSON) and keeps a private copy.
    /// Settings > Termux: the AI, scripts and shell commands run inside Termux.
    pub(super) fn termux_section(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = self.pal;
        ui.add(egui::Label::new(RichText::new("The AI, the scripts it writes and its shell commands run inside Termux (real python3 and a real shell). Do these 3 steps once.").size(12.5).color(p.dim)).wrap());
        let ready = crate::termux::ready();
        ui.label(RichText::new(if ready { "● Termux is set up" } else { "○ Not set up yet" }).strong().color(if ready { p.accent } else { p.gold }));
        ui.add_space(4.0);
        ui.label("1. Install Termux (from F-Droid or its GitHub releases) and open it once.");
        ui.horizontal(|ui| {
            if ui.button("Open Termux").clicked() {
                crate::android_perm::open_package("com.termux");
            }
        });
        ui.label("2. Copy this command, paste it into Termux and press Enter. It installs python, asks for storage access and allows Kryptx.");
        let cmd = crate::termux::setup_command(&self.cfg.repo);
        ui.label(RichText::new(&cmd).monospace().size(11.0).color(p.dim));
        if ui.add(egui::Button::new("Copy setup command").fill(p.accent)).clicked() {
            copy(ctx, cmd);
            self.x.tx_msg = "Copied. Open Termux, long-press and paste, then press Enter.".into();
        }
        ui.label("3. Give Kryptx the permission \"Run commands in Termux environment\".");
        if ui.button("Open Kryptx permissions").clicked() {
            crate::devsh::open_app_settings("com.kryptx.analyzer");
        }
        ui.label(RichText::new("There: Permissions > Additional permissions > Run commands in Termux environment > Allow.").small().color(p.dim));
        ui.add_space(4.0);
        if ui.add_enabled(!self.x.tx_busy, egui::Button::new("Test Termux")).clicked() {
            self.x.tx_busy = true;
            self.x.tx_msg = "Asking Termux…".into();
            let (tx, ctx) = (self.tx.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send(super::Msg::TermuxTest(crate::termux::ping()));
                ctx.request_repaint();
            });
        }
        if !self.x.tx_msg.is_empty() {
            ui.add(egui::Label::new(RichText::new(&self.x.tx_msg).monospace().size(11.5).color(p.cream)).wrap());
        }
    }

    pub(crate) fn mdl_import(&mut self, path: &Path) {
        self.x.mdl_msg = match std::fs::read_to_string(path) {
            Err(e) => format!("Cannot read {}: {e}", path.display()),
            Ok(t) => match crate::profiles::import_text(&t) {
                Ok(p) => {
                    let n: usize = p.iter().map(|x| x.models.len()).sum();
                    self.x.mdl = p;
                    self.x.mdl_loaded = true;
                    format!("Imported {} profiles with {n} models. You can delete the original file now: Kryptx keeps its own private copy.", self.x.mdl.len())
                }
                Err(e) => format!("Import failed: {e}"),
            },
        };
    }

    /// Makes `model` of profile `i` the active AI.
    fn mdl_use(&mut self, i: usize, model: &str) {
        let Some(p) = self.x.mdl.get(i).cloned() else { return };
        let base = self.x.mdl_path.rsplit_once('/').map(|(d, _)| PathBuf::from(d)).unwrap_or_else(config::data_dir);
        match crate::profiles::resolve_key(&p.key, &base).or_else(|e| if p.key.starts_with("file:") { crate::profiles::resolve_key(&p.key, &config::data_dir()).map_err(|_| e) } else { Err(e) }) {
            Ok(key) => {
                let (prov, ep) = crate::profiles::route(&p);
                self.cfg.provider = prov;
                self.cfg.endpoint = ep;
                self.cfg.model = model.to_string();
                self.cfg.api_key = key;
                self.persist();
                self.x.mdl_msg = format!("Now using {} / {model}", p.name);
            }
            Err(e) => self.x.mdl_msg = format!("Key problem for {}: {e}", p.name),
        }
    }

    pub(super) fn models_section(&mut self, ui: &mut egui::Ui) {
        self.mdl_load();
        let p = self.pal;
        ui.add(egui::Label::new(RichText::new("Keep several API keys and models in one JSON file and switch between them here. Keys may be written directly, as \"$ENV_NAME\", or as \"file:key.txt\".").small().color(p.dim)).wrap());
        let found = crate::profiles::candidates();
        ui.horizontal(|ui| {
            field(ui, &mut self.x.mdl_path, "path to kryptx_models.json", false, 1, true);
            if ui.add(egui::Button::new("Import").fill(p.accent)).clicked() {
                let path = PathBuf::from(self.x.mdl_path.trim());
                self.mdl_import(&path);
            }
        });
        for f in &found {
            if ui.link(format!("found: {}", f.display())).clicked() {
                self.x.mdl_path = f.display().to_string();
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Save example file").clicked() {
                let path = config::export_dir().join("kryptx_models.example.json");
                self.x.mdl_msg = match crate::util::write_atomic(&path, crate::profiles::EXAMPLE) {
                    Ok(_) => format!("Saved {}. Edit it, rename to kryptx_models.json, then Import.", path.display()),
                    Err(e) => format!("Cannot save: {e}"),
                };
            }
            if !self.x.mdl.is_empty() && ui.button("Remove all").clicked() {
                let _ = std::fs::remove_file(crate::profiles::store_path());
                self.x.mdl.clear();
                self.x.mdl_msg = "Removed the imported profiles (your active key stays).".into();
            }
        });
        if !self.x.mdl_msg.is_empty() {
            ui.add(egui::Label::new(RichText::new(&self.x.mdl_msg).small().color(p.gold)).wrap());
        }
        let mut pick: Option<(usize, String)> = None;
        for (i, pr) in self.x.mdl.iter().enumerate() {
            ui.add_space(4.0);
            ui.label(RichText::new(format!("{}  ({})", pr.name, pr.provider)).strong().color(p.cream));
            ui.horizontal_wrapped(|ui| {
                for m in &pr.models {
                    let active = self.cfg.model == *m && self.cfg.provider == crate::profiles::route(pr).0;
                    if ui.add(egui::SelectableLabel::new(active, crate::util::short(m, 34))).clicked() {
                        pick = Some((i, m.clone()));
                    }
                }
            });
        }
        if let Some((i, m)) = pick {
            self.mdl_use(i, &m);
        }
    }
}

/// versionName and versionCode read from an APK file's binary manifest.
pub(crate) fn apk_version(path: &Path) -> Option<(String, String)> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let mut buf = Vec::new();
    z.by_name("AndroidManifest.xml").ok()?.read_to_end(&mut buf).ok()?;
    let els = crate::manifest::parse(&buf)?;
    let m = els.iter().find(|e| e.name == "manifest")?;
    Some((m.attr("versionName")?.to_string(), m.attr("versionCode").unwrap_or("?").to_string()))
}
