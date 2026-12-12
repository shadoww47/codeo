//! Command line of the engine; the same flags the Python engine takes (the app switches engines by changing one word).
#[derive(Clone, Debug, Default)]
pub struct Parsed {
    pub provider: String, pub endpoint: String, pub model: String, pub key: String,
    pub files: Vec<String>, pub role: String, pub sandbox: String, pub session: String,
    pub notes: String, pub skills: String, pub ask: String, pub audit: String, pub export: String,
    pub ask_tools: Vec<String>, pub fallback_dir: String, pub fallback: String, pub undo_dir: String,
    pub timeout: u64, pub max_tokens: u64, pub retries: u32, pub max_steps: u32,
    pub agent: bool, pub thinking: bool, pub yolo: bool, pub confine: bool, pub allow_install: bool,
    pub prompt: String,
    /// flags the Rust engine does not handle (plan mode, extensions, chat modes...)
    pub unsupported: Vec<String>,
}

pub struct Cfg {
    pub endpoint: String, pub model: String, pub key: String, pub fallback: String,
    pub timeout: u64, pub max_tokens: u64, pub retries: u32, pub thinking: bool, pub yolo: bool,
}

const PRESETS: [(&str, &str, &str); 9] = [
    ("nvidia", "https://integrate.api.nvidia.com/v1/chat/completions", "meta/llama-3.3-70b-instruct"),
    ("groq", "https://api.groq.com/openai/v1/chat/completions", "llama-3.3-70b-versatile"),
    ("openrouter", "https://openrouter.ai/api/v1/chat/completions", "meta-llama/llama-3.3-70b-instruct"),
    ("openai", "https://api.openai.com/v1/chat/completions", "gpt-4o-mini"),
    ("apinex", "https://apinex.bond/v1/chat/completions", "gpt-4o-mini"),
    ("custom", "http://127.0.0.1:11434/v1/chat/completions", "llama3"),
    ("ollama", "http://127.0.0.1:11434/v1/chat/completions", "llama3.2"),
    ("lmstudio", "http://127.0.0.1:1234/v1/chat/completions", "local-model"),
    ("llamacpp", "http://127.0.0.1:8080/v1/chat/completions", "local"),
];
fn env_key(p: &str) -> &'static str {
    match p { "nvidia" => "NVIDIA_API_KEY", "groq" => "GROQ_API_KEY", "openrouter" => "OPENROUTER_API_KEY", "openai" => "OPENAI_API_KEY", "apinex" => "APINEX_API_KEY", _ => "CODEO_API_KEY" }
}

pub fn parse(argv: &[String]) -> Parsed {
    let mut p = Parsed { provider: std::env::var("CODEO_PROVIDER").unwrap_or_else(|_| "nvidia".into()), sandbox: std::env::var("CODEO_SANDBOX").unwrap_or_else(|_| "codeo_sandbox".into()),
        timeout: 120, max_tokens: 4096, retries: 2, max_steps: 12, ..Default::default() };
    let mut i = 0;
    let mut rest: Vec<String> = vec![];
    while i < argv.len() {
        let a = argv[i].as_str();
        let mut val = || { i += 1; argv.get(i).cloned().unwrap_or_default() };
        match a {
            "-p" | "--provider" => p.provider = val(),
            "-e" | "--endpoint" => p.endpoint = val(),
            "-m" | "--model" => p.model = val(),
            "-k" | "--key" => p.key = val(),
            "-f" | "--file" => { let v = val(); p.files.push(v) }
            "--role" => p.role = val(),
            "--sandbox" => p.sandbox = val(),
            "--session" => p.session = val(),
            "--notes" => p.notes = val(),
            "--skills" => p.skills = val(),
            "--ask" => p.ask = val(),
            "--audit" => p.audit = val(),
            "--export" => p.export = val(),
            "--fallback-dir" => p.fallback_dir = val(),
            "--fallback" => p.fallback = val(),
            "--ask-tools" => p.ask_tools = val().split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
            "--undo-dir" => p.undo_dir = val(),
            "--timeout" => p.timeout = val().parse().unwrap_or(120),
            "--max-tokens" => p.max_tokens = val().parse().unwrap_or(4096),
            "--retries" => p.retries = val().parse().unwrap_or(2),
            "--max-steps" => p.max_steps = val().parse().unwrap_or(12),
            "--agent" => p.agent = true,
            "--thinking" => p.thinking = true,
            "--yolo" => p.yolo = true,
            "--confine" => p.confine = true,
            "--allow-install" => p.allow_install = true,
            "--plan" | "--home" | "--sub" => { p.unsupported.push(a.to_string()); let _ = val(); }
            "--trust" | "--talk" | "--chat" | "--stream" | "--tool-server" => p.unsupported.push(a.to_string()),
            x if x.starts_with("--") && rest.is_empty() => p.unsupported.push(x.to_string()),
            x => rest.push(x.to_string()),
        }
        i += 1;
    }
    p.prompt = rest.join(" ");
    p
}

impl Parsed {
    /// Where file backups for Undo go: --undo-dir, else `undo` next to the ask folder.
    pub fn undo_path(&self) -> String {
        if !self.undo_dir.is_empty() { return self.undo_dir.clone(); }
        if self.ask.is_empty() { return String::new(); }
        std::path::Path::new(&self.ask).canonicalize().unwrap_or_else(|_| self.ask.clone().into()).parent().map(|d| d.join("undo").to_string_lossy().into_owned()).unwrap_or_default()
    }
    /// Why this run must go to the Python engine, or None when Rust can do it.
    pub fn fallback_reason(&self) -> Option<String> {
        if !self.agent { return Some("not an agent run".into()); }
        if self.role != "code" { return Some("only the code role is native".into()); }
        if let Some(u) = self.unsupported.first() { return Some(format!("{u} is handled by the Python engine")); }
        if !self.files.is_empty() { return Some("attached files".into()); }
        if self.prompt.trim().is_empty() { return Some("no task".into()); }
        None
    }
    pub fn cfg(&self) -> Cfg {
        let (ep, model) = PRESETS.iter().find(|x| x.0 == self.provider).map(|x| (x.1, x.2)).unwrap_or((PRESETS[5].1, PRESETS[5].2));
        let key = if !self.key.is_empty() { self.key.clone() } else { std::env::var(env_key(&self.provider)).ok().filter(|k| !k.is_empty()).or_else(|| std::env::var("CODEO_API_KEY").ok()).unwrap_or_default() };
        Cfg { endpoint: if self.endpoint.is_empty() { ep.into() } else { self.endpoint.clone() }, model: if self.model.is_empty() { model.into() } else { self.model.clone() },
            key, fallback: self.fallback.clone(), timeout: self.timeout, max_tokens: self.max_tokens, retries: self.retries, thinking: self.thinking, yolo: self.yolo }
    }
}
