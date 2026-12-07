#!/usr/bin/env python3
"""Kryptx AI Engine v1.0 - zero-dependency (standard library only).

Usage
  ai_engine.py "prompt"                       one-shot answer
  ai_engine.py --stream "prompt"              live SSE streaming
  ai_engine.py --chat                         interactive chat
  ai_engine.py -f script.lua "explain this"   attach file context (.lua/.smali/report.json ...)
  ai_engine.py --agent -f x.lua "decrypt it"  agent: tools + scripts in the sandbox folder (Kryptx default)

Agent safety: every file operation is confined to the sandbox directory
(KRYPTX_SANDBOX, default ./kryptx_sandbox); scripts run with a timeout and
capped output; package installs need --allow-install.
"""
import argparse
import json
import os
import re
import io
import sys
import time
try:
    import subprocess
except ImportError:  # embedded RustPython has no subprocess
    subprocess = None
import html as _html
import shutil
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass, field

try:
    import kryptx_native  # provided by the Rust host inside the embedded interpreter
except ImportError:
    kryptx_native = None


_TIMEOUT = [120]


def _native(req, stream):
    r = json.loads(kryptx_native.http_post(json.dumps(dict(req, stream=stream, timeout=_TIMEOUT[0]))))
    if "error" in r:
        raise RuntimeError(r["error"])
    return r["lines"]


def _cancelled():
    """True when the app's Stop button was pressed (embedded interpreter only)."""
    cf = os.environ.get("KRYPTX_CANCEL_FILE")  # set when the engine runs inside Termux: the app drops this file
    if cf and os.path.exists(cf):
        return True
    try:
        return bool(kryptx_native and kryptx_native.cancelled(""))
    except Exception:
        return False


PRESETS = {
    "nvidia": ("https://integrate.api.nvidia.com/v1/chat/completions", "meta/llama-3.3-70b-instruct", "NVIDIA_API_KEY"),
    "groq": ("https://api.groq.com/openai/v1/chat/completions", "llama-3.3-70b-versatile", "GROQ_API_KEY"),
    "openrouter": ("https://openrouter.ai/api/v1/chat/completions", "meta-llama/llama-3.3-70b-instruct", "OPENROUTER_API_KEY"),
    "openai": ("https://api.openai.com/v1/chat/completions", "gpt-4o-mini", "OPENAI_API_KEY"),
    "apinex": ("https://apinex.bond/v1/chat/completions", "gpt-4o-mini", "APINEX_API_KEY"),
    "custom": ("http://127.0.0.1:11434/v1/chat/completions", "llama3", "KRYPTX_API_KEY"),
    # local / offline models running on the phone (Termux) or your LAN - no key needed
    "ollama": ("http://127.0.0.1:11434/v1/chat/completions", "llama3.2", "KRYPTX_API_KEY"),
    "lmstudio": ("http://127.0.0.1:1234/v1/chat/completions", "local-model", "KRYPTX_API_KEY"),
    "llamacpp": ("http://127.0.0.1:8080/v1/chat/completions", "local", "KRYPTX_API_KEY"),
}
IMAGE_EXT = (".png", ".jpg", ".jpeg", ".webp")
MAX_IMAGE = 4 * 1024 * 1024
SYSTEM = ("You are Kryptx AI, an expert in Lua reverse engineering, deobfuscation, encryption/decryption schemes "
          "(XOR, RC4, Base64, custom VMs), Android APK analysis and Termux scripting. Be concise and concrete; "
          "show code in fenced blocks. Only help with software the user owns or is authorised to analyse.")
MAX_FILE_CHARS = 60000


@dataclass
class Config:
    provider: str = "nvidia"
    endpoint: str = ""
    model: str = ""
    api_key: str = ""
    temperature: float = 0.2
    max_tokens: int = 4096
    timeout: int = 120
    retries: int = 2
    fallback: str = ""
    thinking: bool = True
    yolo: bool = False
    history: list = field(default_factory=list)

    def resolve(self):
        ep, model, env = PRESETS.get(self.provider, PRESETS["custom"])
        self.endpoint = self.endpoint or ep
        self.model = self.model or model
        self.api_key = self.api_key or os.environ.get(env, "") or os.environ.get("KRYPTX_API_KEY", "")
        return self


# --------------------------------------------------------------- transport
def _headers(cfg):
    h = {"Content-Type": "application/json", "Accept": "application/json", "User-Agent": "kryptx-ai/1.0"}
    if cfg.api_key:
        h["Authorization"] = "Bearer " + cfg.api_key
    return h


def _post(cfg, payload, stream):
    """Yield raw response lines. Uses the Rust-provided `kryptx_native` HTTP
    bridge when running inside the embedded RustPython (no `ssl` there)."""
    body = json.dumps(payload).encode()
    if kryptx_native:
        for line in _native({"url": cfg.endpoint, "method": "POST", "headers": _headers(cfg), "body": body.decode()}, stream):
            yield line
        return
    req = urllib.request.Request(cfg.endpoint, data=body, headers=_headers(cfg), method="POST")
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            if stream:
                for raw in r:
                    yield raw.decode("utf-8", "replace").rstrip("\r\n")
            else:
                yield r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        raise RuntimeError("HTTP %s: %s" % (e.code, e.read().decode("utf-8", "replace")[:500]))
    except urllib.error.URLError as e:
        raise RuntimeError("network error: %s" % e.reason)


def _payload(cfg, messages, stream, model=None):
    return {"model": model or cfg.model, "messages": messages, "temperature": cfg.temperature,
            "max_tokens": cfg.max_tokens, "stream": stream}


# --------------------------------------------------------------- resilient chat call
def _retryable(msg):
    m = msg.lower()
    if "cancelled" in m:
        return False
    return any(x in m for x in ("http 429", "http 5", "network error", "timed out", "timeout", "empty reply", "connection", "unexpected response"))


def _sleep(sec):
    t = 0.0
    while t < sec and not _cancelled():
        time.sleep(0.25)
        t += 0.25


def _parse_reply(lines):
    """Return (content, reasoning) from SSE lines or one plain JSON reply."""
    content, reasoning, saw = [], [], False
    for ln in lines:
        if not ln.startswith("data:"):
            continue
        saw = True
        d = ln[5:].strip()
        if d == "[DONE]":
            break
        try:
            ch = json.loads(d)["choices"][0]
        except (ValueError, KeyError, IndexError, TypeError):
            continue
        delta = ch.get("delta") or ch.get("message") or {}
        if delta.get("content"):
            content.append(delta["content"])
        r = delta.get("reasoning_content") or delta.get("reasoning")
        if r:
            reasoning.append(r)
    if saw:
        return "".join(content), "".join(reasoning)
    raw = "".join(lines)
    try:
        m = json.loads(raw)["choices"][0]["message"]
        return m.get("content") or "", m.get("reasoning_content") or ""
    except (ValueError, KeyError, IndexError, TypeError):
        raise RuntimeError("unexpected response: " + raw[:300])


def _chat_once(cfg, model, msgs):
    _TIMEOUT[0] = cfg.timeout
    if kryptx_native:
        lines = list(_post(cfg, _payload(cfg, msgs, True, model), True))
    else:
        lines = list(_post(cfg, _payload(cfg, msgs, False, model), False))
    content, reasoning = _parse_reply(lines)
    if not content.strip():
        raise RuntimeError("empty reply from %s" % model)
    return content, reasoning


def chat(cfg, msgs, log):
    """One model call with retries and optional fallback model. Returns (content, reasoning)."""
    models = [cfg.model] + ([cfg.fallback] if cfg.fallback and cfg.fallback != cfg.model else [])
    last = None
    for mi, model in enumerate(models):
        for attempt in range(cfg.retries + 1):
            if _cancelled():
                raise RuntimeError("cancelled")
            try:
                return _chat_once(cfg, model, msgs)
            except RuntimeError as e:
                last = e
                if not _retryable(str(e)):
                    raise
                if attempt < cfg.retries:
                    log.write("~ %s - retry %d/%d\n" % (str(e)[:120], attempt + 1, cfg.retries))
                    _sleep(1.5 * (attempt + 1))
        if mi + 1 < len(models):
            log.write("~ switching to fallback model %s\n" % models[mi + 1])
    raise last



# --------------------------------------------------------------- API
def ask(cfg, prompt, system=SYSTEM, keep=False):
    msgs = [{"role": "system", "content": system}] + (cfg.history if keep else []) + [{"role": "user", "content": prompt}]
    raw = "".join(_post(cfg, _payload(cfg, msgs, False), False))
    try:
        text = json.loads(raw)["choices"][0]["message"]["content"]
    except (KeyError, IndexError, ValueError):
        raise RuntimeError("unexpected response: " + raw[:300])
    if keep:
        cfg.history += [{"role": "user", "content": prompt}, {"role": "assistant", "content": text}]
    return text


def ask_stream(cfg, prompt, system=SYSTEM, keep=False, out=None):
    out = out or sys.stdout
    msgs = [{"role": "system", "content": system}] + (cfg.history if keep else []) + [{"role": "user", "content": prompt}]
    full = []
    for line in _post(cfg, _payload(cfg, msgs, True), True):
        if not line.startswith("data:"):
            continue
        data = line[5:].strip()
        if data == "[DONE]":
            break
        try:
            delta = json.loads(data)["choices"][0].get("delta", {}).get("content") or ""
        except (ValueError, KeyError, IndexError):
            continue
        if delta:
            full.append(delta)
            out.write(delta)
            out.flush()
    out.write("\n")
    text = "".join(full)
    if keep:
        cfg.history += [{"role": "user", "content": _hist_text(prompt)}, {"role": "assistant", "content": text}]
    return text


IMAGE_TYPES = {".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".webp": "image/webp", ".gif": "image/gif"}


def _hist_text(p):
    """History keeps only the words of a message that had images (base64 would swamp the context)."""
    if isinstance(p, list):
        return "".join(x.get("text", "") for x in p if x.get("type") == "text") + "\n[an image was attached here]"
    return p


def image_parts(paths):
    """OpenAI-style image parts for vision models; images over 5 MB are skipped."""
    import base64
    out = []
    for p in paths:
        mt = IMAGE_TYPES.get(os.path.splitext(p)[1].lower())
        if not mt:
            continue
        try:
            with open(p, "rb") as f:
                data = f.read(5_000_001)
        except OSError:
            continue
        if len(data) > 5_000_000:
            continue
        out.append({"type": "image_url", "image_url": {"url": "data:%s;base64,%s" % (mt, base64.b64encode(data).decode())}})
    return out


def file_context(paths):
    parts = []
    for p in paths:
        try:
            with open(p, "rb") as f:
                data = f.read(MAX_FILE_CHARS * 2)
        except OSError as e:
            parts.append("[could not read %s: %s]" % (p, e))
            continue
        if data.startswith(b"\x1bLua") or data.startswith(b"\x1bLJ") or data.count(b"\x00") > len(data) // 20:
            txt = "[binary %d bytes, hex head] " % len(data) + data[:256].hex()
        else:
            txt = data.decode("utf-8", "replace")[:MAX_FILE_CHARS]
        parts.append("=== FILE: %s ===\n%s\n=== END FILE ===" % (os.path.basename(p), txt))
    return "\n\n".join(parts)


# --------------------------------------------------------------- web tools
def _http(url, method="GET", headers=None, body=None, timeout=30, limit=2000000):
    if not re.match(r"^https?://", url):
        raise ValueError("only http(s) URLs are allowed")
    h = {"User-Agent": "Mozilla/5.0 kryptx-ai/1.0"}
    h.update(headers or {})
    if kryptx_native:
        return "".join(_native({"url": url, "method": method, "headers": h, "body": body or ""}, False))[:limit]
    req = urllib.request.Request(url, data=body.encode() if body else None, headers=h, method=method)
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.read(limit).decode("utf-8", "replace")


def _strip(s):
    s = re.sub(r"(?is)<(script|style)[^>]*>.*?</\1>", " ", s)
    return re.sub(r"\s+", " ", _html.unescape(re.sub(r"<[^>]+>", " ", s))).strip()


def web_search(query, n=6):
    """DuckDuckGo HTML search (no API key). Override with KRYPTX_SEARCH_URL."""
    base = os.environ.get("KRYPTX_SEARCH_URL", "https://html.duckduckgo.com/html/")
    page = _http(base, "POST", {"Content-Type": "application/x-www-form-urlencoded"}, urllib.parse.urlencode({"q": query}))
    out = []
    for m in re.finditer(r'class="result__a"[^>]*href="([^"]+)"[^>]*>(.*?)</a>(.*?)(?=class="result__a"|\Z)', page, re.S):
        u = re.search(r"uddg=([^&\"]+)", m.group(1))
        url = urllib.parse.unquote(u.group(1)) if u else m.group(1)
        sn = re.search(r'class="result__snippet"[^>]*>(.*?)</a>', m.group(3), re.S)
        out.append("%d. %s\n   %s\n   %s" % (len(out) + 1, _strip(m.group(2)), url, _strip(sn.group(1)) if sn else ""))
        if len(out) >= n:
            break
    return "\n".join(out) or "no results"


# Lua harness: hooks load/loadstring to dump every decoded layer; removes io/os/debug/require.
HOOK_LUA = """-- kryptx_hook.lua  usage: lua kryptx_hook.lua target.lua
local target = arg[1]
local n = 0
local real_load = loadstring or load
local sethook, _setfenv = debug and debug.sethook, setfenv
local function dump(s, tag)
  n = n + 1
  local f = io.open("dump_" .. n .. ".lua", "wb"); f:write(s); f:close()
  print("[hook] " .. tag .. " -> dump_" .. n .. ".lua (" .. #s .. " bytes)")
end
local env = {}
for k, v in pairs(_G) do env[k] = v end
env._G = env
local function hooked(s, ...)
  if type(s) == "string" then dump(s, "load") end
  local fn, err = real_load(s, ...)
  if fn and _setfenv then _setfenv(fn, env) end
  return fn, err
end
env.loadstring, env.load = hooked, hooked
env.io, env.os, env.debug, env.require, env.dofile, env.loadfile, env.package = nil, {clock = os.clock, time = os.time, date = os.date}, nil, nil, nil, nil, nil
local stub; stub = setmetatable({}, {__index = function() return stub end, __call = function() return stub end})
env.game, env.workspace, env.script = stub, stub, stub
local src = io.open(target, "rb"):read("*a")
local fn, err = real_load(src, "=target")
if not fn then print("[hook] cannot load target: " .. tostring(err)); os.exit(1) end
if _setfenv then _setfenv(fn, env) end
if sethook then sethook(function() error("kryptx: instruction limit") end, "", 20000000) end
local ok, e = pcall(fn)
print("[hook] finished: " .. tostring(ok) .. " " .. tostring(e) .. " ; layers dumped: " .. n)
"""

CHAT_SYSTEM = ("You are Codeo, a helpful, honest and clear AI assistant for everyday questions, writing, learning and "
               "programming in any language. Answer directly. Use fenced code blocks with the language name for code. "
               "You cannot run commands in this mode; if the user wants code run, built or tested, tell them to switch to Code mode.")
CODE_ROLE = ("You are Codeo, a coding agent for ANY programming language (Python, JavaScript/TypeScript, Kotlin, Java, C, C++, Rust, Go, "
             "Lua, shell, SQL, web and more). The sandbox folder is the user's project. Read the existing files first, make small focused "
             "changes, then run, build and test the code and fix what fails. Install missing compilers or runtimes with pkg in the shell "
             "(Termux). Reply to the user in the language they write in.")
ROLE = [""]


def run_talk(cfg, prompt, files, session):
    """Chat mode: one streamed reply, no tools. The conversation is kept in the session file."""
    hist = []
    if session:
        try:
            with open(session) as f:
                hist = json.load(f)
        except (OSError, ValueError):
            hist = []
    cfg.history = hist if isinstance(hist, list) else []
    full = prompt
    others = [f for f in (files or []) if os.path.splitext(f)[1].lower() not in IMAGE_TYPES]
    if others:
        full = file_context(others) + "\n\n" + prompt
    imgs = image_parts(files or [])
    if imgs:
        full = [{"type": "text", "text": full}] + imgs
    ask_stream(cfg, full, system=CHAT_SYSTEM, keep=True)
    if session:
        try:
            with open(session, "w") as f:
                json.dump(cfg.history[-60:], f)
        except OSError:
            pass


# --------------------------------------------------------------- agent sandbox
AGENT_SYSTEM = SYSTEM + """

You are Kryptx, a terminal reverse-engineering agent (like Claude Code) working in a private sandbox folder.
Specialities: Lua (source/bytecode, MoonSec, IronBrew, Prometheus, Luraph loaders), APK/DEX/smali, native ELF .so, any binary.
Each turn reply with EXACTLY ONE JSON object and nothing else:
{"action":"kryptx","args":["inspect","file.bin"]}   built-in Rust engines, ALWAYS try first:
     inspect <f>   auto-detects Lua/APK/DEX/ELF/other and reports
     deobf <f>     peel loadstring layers + decrypt + deobfuscate Lua, auto-runs the hooked Lua runner when code is still loaded at runtime -> <f>.deobf.lua
     beautify <f> / minify <f>   pretty-print or minify Lua      dex <f> [--filter text]   list classes of a .dex or APK      patch <f> --offset N --bytes "90 90"   hex-patch bytes
     decrypt <f> --auto | --method xor|rc4|xor-b64|rc4-b64 --key K     encrypt <f> --method xor|rc4 --key K
     strings <f> --min 6      hex <f> --offset 0 --len 256      elf <f>      apk <f>      run <f> --secs 10 (same as lua_hook)      search <query> <paths...> [--hex] [--max 200] (text/bytes across files, folders, inside APK/ZIP)      report <f> (Markdown report)      bundle [--sandbox] [--copy]
     secrets <f>   URLs, IPs, API keys, tokens, hashes, base64 blobs in any file or APK (also scans inside zips)
     manifest <apk>   decoded AndroidManifest: package, SDK, permissions (risky marked !), components, flags
     lstrings <f>   hidden Lua strings: escapes, base64/hex, string.char, byte tables, single-byte XOR -> <f>.strings.txt
     full <f>   one-shot pipeline: inspect + deobf + lstrings + secrets + clean -> <f>.full.md
     clean <f>  fold constants, drop dead `if false` blocks, rename junk locals (l_1_0, IIlI, _0x..) -> <f>.clean.lua
     html <f.md>  styled HTML report (user prints to PDF from a browser)
{"action":"read_file","name":"x"}  {"action":"write_file","name":"x.py","content":"..."}  {"action":"list_files"}
{"action":"grep","name":"x.lua","pattern":"loadstring|http"}
{"action":"run_python","name":"x.py"}                    run a script you wrote (inside the sandbox)
{"action":"lua_hook","name":"x.lua"}                     run the target in a hooked, sandboxed real Lua 5.4: captures every loadstring layer (<f>.layerN_*.lua) and traces URLs/API calls (<f>.trace.txt). Best for VM loaders (MoonSec, IronBrew, Prometheus, Luraph) and for any script whose payload only appears at runtime
{"action":"web_search","query":"..."}  {"action":"fetch_url","url":"https://..."}  {"action":"download","url":"https://...","name":"t.py"}
{"action":"install","package":"name"}                    install a pure-Python package from PyPI into the sandbox (pkgs/), then import it in run_python scripts
{"action":"sh","cmd":"ls -la; python3 x.py","secs":30}  run a shell command inside the sandbox folder (like Termux; needs YOLO mode). Tools you download into bin/ are on PATH
   On Android the shell also has: getprop ro.product.model, wm size, pm list packages, am start -a android.intent.action.VIEW -d URL, monkey -p com.termux 1 (open an app)
{"action":"unzip","name":"a.zip","dest":"out"}           extract an archive inside the sandbox
{"action":"export","name":"x.dec.lua"}                   copy a result to the user's output folder (Download/kryptx_out). Files you create or change are also exported automatically at the end
{"action":"skill","name":"lua-obfuscators"}               load an expert skill (a playbook) listed under "Skills" and follow it; do this first when a skill matches the task
{"action":"plugin_tool"/"mcp": see the lists below when plugins or MCP servers exist
{"action":"note","text":"one fact worth remembering"}      save a finding (key, algorithm, TODO) to the user's notes for this chat; notes are shown to you at the start of every later turn
{"action":"final","answer":"short summary for the user, name any output files"}
Format the final answer in Markdown (short headings, bullets, fenced code blocks).
Rules: be efficient, prefer built-in engines, then lua_hook for VM loaders, then web_search + your own script.
Write big outputs to files; never print huge data. Always finish with a final answer."""

CODE_AGENT_SYSTEM = """You are Codeo, a coding agent (like Claude Code) working in the user's project folder (the sandbox).
You help with any programming language: write, read, run, build, test and fix code.
Each turn reply with EXACTLY ONE JSON object and nothing else:
{"action":"list_files"}  {"action":"read_file","name":"x"}  {"action":"write_file","name":"x.py","content":"..."}
{"action":"grep","name":"x.py","pattern":"TODO|fixme"}
{"action":"plan","steps":["read the code","fix the bug","run the tests"],"done":[1]}   for any task with 3 or more steps, send a plan FIRST (max 8 short steps); send it again with "done" step numbers as you finish steps
{"action":"run_python","name":"x.py"}                    run a Python script you wrote (inside the sandbox)
{"action":"sh","cmd":"cargo test; ls -la","secs":60}   run a shell command inside the project folder (build, test, git, compilers). Tools you download into bin/ are on PATH
   On Android the shell also has: getprop ro.product.model, wm size, pm list packages, am start -a android.intent.action.VIEW -d URL
{"action":"install","package":"name"}                    install a pure-Python package from PyPI into the sandbox (pkgs/)
{"action":"web_search","query":"..."}  {"action":"fetch_url","url":"https://..."}  {"action":"download","url":"https://...","name":"t.py"}
{"action":"unzip","name":"a.zip","dest":"out"}           extract an archive inside the sandbox
{"action":"export","name":"x.zip"}                       copy a result to the user's output folder. Files you create or change are also exported automatically at the end
{"action":"skill","name":"..."}                          load a playbook listed under "Skills" and follow it; do this first when one matches the task
{"action":"plugin_tool"/"mcp": see the lists below when plugins or MCP servers exist
{"action":"note","text":"one fact worth remembering"}      save a finding (decision, TODO) to the user's notes for this chat
{"action":"final","answer":"short summary for the user, name any files you changed"}
Format the final answer in Markdown (short headings, bullets, fenced code blocks).
Rules: read before you edit, make small focused changes, run the tests or the program to check your work, install missing tools instead of giving up,
write big outputs to files and never print huge data. Always finish with a final answer."""


KRYPTX_SUBCMDS = {"decrypt", "deobf", "inspect", "encrypt", "strings", "hex", "elf", "apk", "run", "search", "report", "bundle", "beautify", "minify", "patch", "dex", "secrets", "manifest", "lstrings", "full", "clean", "html"}


class Sandbox:
    @staticmethod
    def _probe(d):
        """True when we can create, write, read back and delete a file in d."""
        try:
            os.makedirs(d, exist_ok=True)
            t = os.path.join(d, ".kx_probe")
            with open(t, "w") as f:
                f.write("ok")
            with open(t) as f:
                good = f.read() == "ok"
            os.remove(t)
            return good
        except OSError:
            return False

    def __init__(self, root, allow_install=False, timeout=30, allow_exec=True, allow_shell=False, export_dir="", fallback_dir="", confine=False):
        self.root = os.path.abspath(root)
        self.fallback_dir = os.path.abspath(fallback_dir) if fallback_dir else ""
        self.switched = False
        if not self._probe(self.root) and self.fallback_dir and self._probe(self.fallback_dir):
            self.root, self.switched = self.fallback_dir, True
        os.makedirs(self.root, exist_ok=True)
        self.allow_install, self.timeout, self.allow_exec = allow_install, timeout, allow_exec
        self.allow_shell, self.export_dir = allow_shell, export_dir
        self.confine = confine
        self.downloaded = set()
        self.base = {}
        pk = os.path.join(self.root, "pkgs")  # installed packages are importable from scripts the agent runs
        if pk not in sys.path:
            sys.path.insert(0, pk)

    _SKIP_TOP = ("pkgs", "tmp", "bin")

    def _snapshot(self):
        snap = {}
        for dp, dn, fn in os.walk(self.root):
            rel = os.path.relpath(dp, self.root)
            if rel.split(os.sep)[0] in self._SKIP_TOP:
                dn[:] = []
                continue
            for f in fn:
                if f.startswith(".") or (f.startswith("session") and f.endswith(".json")):
                    continue
                fp = os.path.join(dp, f)
                try:
                    st = os.stat(fp)
                    snap[os.path.relpath(fp, self.root)] = (int(st.st_mtime), st.st_size)
                except OSError:
                    pass
        return snap

    def mark(self):
        """Remember the files that exist now; whatever changes afterwards counts as the agent's output."""
        self.base = self._snapshot()

    def _export_target(self):
        return self.export_dir or os.path.join(os.getcwd(), "kryptx_out")

    def export(self, rels):
        dst = self._export_target()
        os.makedirs(dst, exist_ok=True)
        done = []
        for rel in rels:
            src = self.path(rel)
            if os.path.isdir(src):
                continue
            name = os.path.basename(rel)
            out = os.path.join(dst, name)
            try:
                if os.path.exists(out) and open(out, "rb").read() != open(src, "rb").read():
                    stem, ext = os.path.splitext(name)
                    out = os.path.join(dst, "%s_%d%s" % (stem, int(time.time()), ext))
                shutil.copyfile(src, out)
                done.append(out)
            except OSError as e:
                done.append("! %s: %s" % (name, e))
        return done

    def auto_export(self):
        if not self.export_dir:
            return []
        now = self._snapshot()
        new = sorted(r for r, v in now.items() if self.base.get(r) != v)
        return self.export(new[:60]) if new else []

    def _pypi_install(self, pkg, depth=0, done=None):
        done = done if done is not None else set()
        key = pkg.lower().replace("_", "-")
        if key in done or len(done) >= 8:
            return []
        done.add(key)
        try:
            meta = json.loads(_http("https://pypi.org/pypi/%s/json" % pkg, limit=3000000))
        except Exception as e:
            return ["%s: not found on PyPI (%s)" % (pkg, e)]
        whl = next((u for u in meta.get("urls", []) if u.get("filename", "").endswith("-none-any.whl")), None)
        if not whl:
            return ["%s: no pure-Python wheel (native packages cannot run on the phone)" % pkg]
        pk = self.path("pkgs")
        os.makedirs(pk, exist_ok=True)
        tmp = os.path.join(pk, "_" + whl["filename"])
        r = kryptx_native.fetch_file(json.dumps({"url": whl["url"], "path": tmp, "limit": 30000000}))
        if not r.startswith("ok"):
            return ["%s: %s" % (pkg, r)]
        u = kryptx_native.unzip(json.dumps({"zip": tmp, "dest": pk}))
        try:
            os.remove(tmp)
        except OSError:
            pass
        out = ["%s %s: %s files" % (pkg, meta.get("info", {}).get("version", "?"), u.replace("ok ", ""))]
        if depth < 2:
            for req in meta.get("info", {}).get("requires_dist") or []:
                if ";" in req:  # skip environment markers and extras
                    continue
                m = re.match(r"[A-Za-z0-9._-]+", req)
                if m:
                    out += self._pypi_install(m.group(0), depth + 1, done)
        return out

    def path(self, name):
        p = os.path.abspath(os.path.join(self.root, name))
        if p != self.root and not p.startswith(self.root + os.sep):
            raise ValueError("path escapes sandbox: %r" % name)
        return p

    def _inproc(self, name):
        """Fallback when no subprocess/OS python exists (embedded RustPython): exec inside the sandbox cwd."""
        old, cwd, buf = sys.stdout, os.getcwd(), io.StringIO()
        sys.stdout = buf
        try:
            os.chdir(self.root)
            with open(self.path(name), encoding="utf-8") as f:
                exec(compile(f.read(), name, "exec"), {"__name__": "__main__"})
            return "exit 0 (in-process, no timeout)\n" + buf.getvalue()[:4000]
        except BaseException as e:
            return "error: %s: %s\n%s" % (type(e).__name__, e, buf.getvalue()[:2000])
        finally:
            sys.stdout = old
            os.chdir(cwd)

    def _kx(self, args):
        exe = os.environ.get("KRYPTX_BIN", "kryptx")
        if os.path.isabs(exe) and not os.path.exists(exe):
            return "the kryptx helper tool is not installed in Termux (the user can run the Kryptx setup command again: Settings > Termux). Do the analysis with run_python scripts meanwhile."
        return self._run([exe] + args)

    _CONFINE_BAD = ("sudo ", " su ", "doas ", "mkfs", "shutdown", "reboot", "| sh", "|sh", "| bash", "|bash", "format c:", "del /s", "rd /s", "rmdir /s")

    def _outside(self, cmd):
        """Auto-run mode: refuse commands that point outside the project folder.
        A guard rail against mistakes, not a security sandbox (use /yolo to switch it off)."""
        low = " %s " % cmd.lower()
        for bad in self._CONFINE_BAD:
            if bad in low:
                return "denied: %r is not allowed in auto-run mode (the user can type /yolo to allow everything)" % bad.strip()
        try:
            import shlex
            toks = shlex.split(cmd, posix=(os.name != "nt"))
        except Exception:
            toks = cmd.split()
        for raw in toks:
            t = raw.strip("\"';|&()<>")
            if "=" in t and not t.startswith(("/", "~", ".")):
                t = t.split("=", 1)[1]
            if not t or t.startswith("-"):
                continue
            if t.startswith(("~", "$HOME", "%")):
                return "denied: %s is outside the project folder (auto-run stays inside %s; the user can type /yolo to allow everything)" % (t, self.root)
            norm = t.replace("\\", "/")
            drive = len(t) > 2 and t[1] == ":" and t[2] in "\\/"
            if not (norm.startswith("/") or drive or ".." in norm.split("/")):
                continue
            p = os.path.abspath(os.path.join(self.root, t))
            inside = p == self.root or p.startswith(self.root + os.sep)
            if not inside and not p.startswith(("/dev/null", "/usr/", "/bin/", "/lib/")):
                return "denied: %s is outside the project folder (auto-run stays inside %s; the user can type /yolo to allow everything)" % (t, self.root)
        return ""

    def _run(self, argv):
        env = dict(os.environ)
        env["PYTHONPATH"] = os.path.join(self.root, "pkgs")
        try:
            r = subprocess.run(argv, cwd=self.root, capture_output=True, timeout=self.timeout, env=env)
            return ("exit %d\n" % r.returncode + (r.stdout + r.stderr).decode("utf-8", "replace"))[:4000]
        except subprocess.TimeoutExpired:
            return "timeout after %ds" % self.timeout

    def act(self, a):
        """Run one action; when the workspace is denied (permission / read-only), move to the fallback folder and retry once."""
        try:
            return self._act(a)
        except (PermissionError, OSError) as e:
            denied = isinstance(e, PermissionError) or getattr(e, "errno", 0) in (1, 13, 30)
            if not denied or not self.fallback_dir or self.root == self.fallback_dir or not self._probe(self.fallback_dir):
                raise
            old = self.root
            self.root, self.switched = self.fallback_dir, True
            pk = os.path.join(self.root, "pkgs")
            if pk not in sys.path:
                sys.path.insert(0, pk)
            return "[workspace denied (%s); switched to %s]\n" % (e.strerror or e, self.root) + self._act(a)

    undo_dir = ""
    last_diff = None
    _undo_id = ""

    def _backup(self, name, target, old):
        """Keep the previous version so the app can offer Undo."""
        self._undo_id = ""
        if not self.undo_dir:
            return
        try:
            os.makedirs(self.undo_dir, exist_ok=True)
            uid = str(int(time.time() * 10))
            while os.path.exists(os.path.join(self.undo_dir, uid + ".json")):
                uid = str(int(uid) + 1)
            with open(os.path.join(self.undo_dir, uid + ".json"), "w", encoding="utf-8") as m:
                json.dump({"path": target, "existed": old is not None}, m)
            if old is not None:
                with open(os.path.join(self.undo_dir, uid + ".bak"), "w", encoding="utf-8") as b:
                    b.write(old)
            self._undo_id = uid
            files = sorted(f for f in os.listdir(self.undo_dir) if f.endswith(".json"))
            for f in files[:-60]:
                for ext_ in (".json", ".bak"):
                    try:
                        os.remove(os.path.join(self.undo_dir, f[:-5] + ext_))
                    except OSError:
                        pass
        except OSError:
            self._undo_id = ""

    def _diff(self, name, old, new):
        import difflib
        if old is None:
            lines = ["+" + ln for ln in new.splitlines()[:40]]
            adds, dels = len(new.splitlines()), 0
        else:
            if old == new:
                self.last_diff = None
                return
            d = list(difflib.unified_diff(old.splitlines(), new.splitlines(), lineterm="", n=2))[2:]
            adds = sum(1 for x in d if x.startswith("+"))
            dels = sum(1 for x in d if x.startswith("-"))
            lines = d[:80]
        head = "\u0394 %s (+%d -%d)%s%s" % (name, adds, dels, " new" if old is None else "", (" #" + self._undo_id) if self._undo_id else "")
        self.last_diff = [head] + ["\u2502" + ln for ln in lines]

    def _act(self, a):
        k = a.get("action")
        if k == "write_file":
            target = self.path(a["name"])
            new = a.get("content", "")
            old = None
            if os.path.isfile(target):
                try:
                    with open(target, "r", encoding="utf-8") as f0:
                        old = f0.read(400000)
                except (OSError, UnicodeDecodeError):
                    old = None
            self._backup(a["name"], target, old)
            with open(target, "w", encoding="utf-8") as f:
                f.write(new)
            self._diff(a["name"], old, new)
            return "wrote %s (%d chars)" % (a["name"], len(new))
        if k == "read_file":
            with open(self.path(a["name"]), "rb") as f:
                return f.read(6000).decode("utf-8", "replace")
        if k == "list_files":
            return "\n".join(sorted(os.listdir(self.root))) or "(empty)"
        if k == "grep":
            pat = re.compile(str(a.get("pattern", "")), re.I)
            with open(self.path(a["name"]), "rb") as f:
                hits = ["%d: %s" % (i, ln.strip()[:200]) for i, ln in enumerate(f.read(8000000).decode("utf-8", "replace").splitlines(), 1) if pat.search(ln)]
            return "\n".join(hits[:60]) + ("\n… %d matches" % len(hits) if len(hits) > 60 else "") if hits else "no matches"
        if k == "web_search":
            return web_search(str(a.get("query", "")))[:4000]
        if k == "fetch_url":
            page = _http(str(a.get("url", "")))
            txt = (_strip(page) if "<" in page[:500] else page)[:6000]
            if len(txt) < 200 and "<" in page[:500]:
                txt += "\n(hint: this page is mostly JavaScript, so its content is not available through fetch_url. Do not keep fetching its scripts; use another source or answer with what you have.)"
            return txt
        if k == "sh":
            if not self.allow_shell:
                return "denied: shell commands need YOLO mode (turn it on with /yolo)"
            cmd = str(a.get("cmd", "")).strip()
            if not cmd:
                return "error: empty cmd"
            secs = max(1, min(int(a.get("secs", 30)), 300))
            low = " %s " % re.sub(r"[\n;&|]", " ", cmd.lower())
            for bad in (" rm -rf /", " rm -fr /", " mkfs", " dd if=", " reboot ", " su ", " pm uninstall", " pm clear", "/data/data"):
                if bad in low:
                    return "denied: blocked command pattern %r" % bad.strip()
            if self.confine:
                why = self._outside(cmd)
                if why:
                    return why
            if kryptx_native is not None and hasattr(kryptx_native, "sh"):
                return kryptx_native.sh(json.dumps({"cmd": cmd, "cwd": self.root, "secs": secs}))[:8000]
            if subprocess is None:
                return "error: no shell available in this build"
            old = self.timeout
            self.timeout = secs
            try:
                return self._run(["sh", "-c", cmd])
            finally:
                self.timeout = old
        if k == "unzip":
            if kryptx_native is None:
                return self._run(["unzip", "-o", self.path(a["name"]), "-d", self.path(str(a.get("dest", "out")))])
            return kryptx_native.unzip(json.dumps({"zip": self.path(a["name"]), "dest": self.path(str(a.get("dest", "out")))}))
        if k == "export":
            names = a.get("names") or [a.get("name")]
            res = self.export([str(n) for n in names if n])
            return "exported to %s:\n%s" % (self._export_target(), "\n".join(res)) if res else "nothing to export"
        if k == "download" and kryptx_native is not None and hasattr(kryptx_native, "fetch_file"):
            name = str(a.get("name") or os.path.basename(urllib.parse.urlparse(str(a.get("url", ""))).path) or "download.bin")
            r = kryptx_native.fetch_file(json.dumps({"url": str(a.get("url", "")), "path": self.path(name), "limit": 50000000}))
            if r.startswith("ok"):
                self.downloaded.add(name)
                return "downloaded %s (%s bytes). Use sh / run_python / unzip on it." % (name, r[3:])
            return r
        if k == "download":
            name = str(a.get("name") or os.path.basename(urllib.parse.urlparse(str(a.get("url", ""))).path) or "download.txt")
            data = _http(str(a.get("url", "")), limit=5000000)
            with open(self.path(name), "w", encoding="utf-8") as f:
                f.write(data)
            self.downloaded.add(name)
            return "downloaded %s (%d chars). Run it with run_python if you need it." % (name, len(data))
        if k == "lua_hook":
            args = ["--out", self.root, "run", self.path(a["name"]), "--secs", str(min(int(a.get("secs", 10)), 60))]
            if subprocess is None:  # embedded: the Rust host has real Lua inside
                os.chdir(self.root)
                return kryptx_native.kryptx(args)[:4000]
            return self._kx(args)
        if k == "run_python":
            if subprocess is None:
                return self._inproc(a["name"])
            return self._run([sys.executable or "python3", self.path(a["name"])])
        if k == "kryptx":
            args = [str(x) for x in a.get("args", [])]
            if not args or args[0] not in KRYPTX_SUBCMDS:
                return "denied: subcommand must be one of %s" % sorted(KRYPTX_SUBCMDS)
            for x in args[1:]:  # keep file args inside the sandbox
                if not x.startswith("-") and os.path.sep in x:
                    self.path(x)
            args = ["--out", self.root] + args
            if subprocess is None:  # embedded: call the Rust engines directly
                os.chdir(self.root)
                return kryptx_native.kryptx(args)[:4000]
            return self._kx(args)
        if k == "install":
            pkg = str(a.get("package", ""))
            if not re.fullmatch(r"[A-Za-z0-9._-]{1,60}", pkg):
                return "denied: bad package name"
            ok = self.allow_install
            if not ok and sys.stdin and sys.stdin.isatty():
                ok = input("AI wants to install %r into the sandbox. Allow? [y/N] " % pkg).strip().lower() == "y"
            if not ok:
                return "denied: install needs approval (run with --allow-install)"
            if subprocess is None or not sys.executable:
                if kryptx_native is None or not hasattr(kryptx_native, "fetch_file"):
                    return "install unavailable in this build"
                return "\n".join(self._pypi_install(pkg))[:3000] + "\n(import it from a run_python script; native packages are not supported)"
            return self._run([sys.executable or "python3", "-m", "pip", "install", "--target", os.path.join(self.root, "pkgs"), pkg])
        return "unknown action %r" % k


def extract_json(text):
    dec = json.JSONDecoder()
    for m in re.finditer(r"\{", text):
        try:
            obj, _ = dec.raw_decode(text[m.start():])
        except ValueError:
            continue
        if isinstance(obj, dict) and "action" in obj:
            return obj
    raise ValueError("no JSON action found")


SESSION_KEEP = 40


def _brief(act):
    k = act.get("action")
    if k == "kryptx":
        return " ".join(str(x) for x in act.get("args", []))
    for key in ("name", "query", "url", "package", "pattern"):
        if act.get(key):
            return str(act[key])[:80]
    return ""


def _print_result(log, text, max_lines=14):
    lines = (text or "(no output)").rstrip().split("\n")
    for i, ln in enumerate(lines[:max_lines]):
        log.write(("  └ " if i == 0 else "    ") + ln[:200] + "\n")
    if len(lines) > max_lines:
        log.write("    … +%d more lines\n" % (len(lines) - max_lines))


def _load_session(path):
    try:
        with open(path, encoding="utf-8") as f:
            data = json.load(f)
        return [m for m in data if m.get("role") in ("user", "assistant")][-SESSION_KEEP:]
    except (OSError, ValueError):
        return []


def _text_of(c):
    """Message content as plain text; image parts (base64) are never stored in the session file."""
    if isinstance(c, list):
        return " ".join(p.get("text", "") if p.get("type") == "text" else "[image]" for p in c)
    return c


def _save_session(path, msgs):
    keep = [{"role": m["role"], "content": _text_of(m["content"])[:4000]} for m in msgs if m["role"] != "system"][-SESSION_KEEP:]
    try:
        with open(path, "w", encoding="utf-8") as f:
            json.dump(keep, f)
    except OSError:
        pass


def _audit(path, act, result):
    """Append one JSON line per tool call so the user can review everything the agent did."""
    if not path:
        return
    try:
        import time
        rec = {"t": time.strftime("%Y-%m-%d %H:%M:%S"), "action": act.get("action"), "what": _brief(act)[:160],
               "ok": not str(result).startswith(("error", "denied", "blocked")), "result": str(result)[:160].replace("\n", " ")}
        with open(path, "a", encoding="utf-8") as f:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
    except Exception:
        pass


def _read_notes(path):
    try:
        with open(path, encoding="utf-8") as f:
            return f.read()[-4000:].strip()
    except Exception:
        return ""


def _load_skills(path):
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f).get("skills", [])
    except Exception:
        return []


ASK_TOOLS = ("sh", "write_file", "run_python", "install", "download", "unzip", "export", "setup", "mcp", "plugin_tool")


def _describe(act):
    k = act.get("action")
    if k == "sh":
        return str(act.get("cmd", ""))[:300]
    if k == "write_file":
        c = str(act.get("content", ""))
        return "%s (%d lines)" % (act.get("name"), c.count("\n") + 1)
    if k in ("run_python", "unzip", "export"):
        return str(act.get("name") or act.get("names") or "")
    if k == "install":
        return "pip package " + str(act.get("package", ""))
    if k == "download":
        return str(act.get("url", ""))[:200]
    if k == "mcp":
        return "%s / %s %s" % (act.get("server"), act.get("tool"), json.dumps(act.get("args", {}))[:150])
    if k == "plugin_tool":
        return "%s %s" % (act.get("name"), json.dumps(act.get("args", {}))[:150])
    if k == "setup":
        return "%s %s" % (act.get("what"), " ".join(str(x) for x in act.get("args", [])))[:300]
    return _brief(act)


def _always(ask_dir):
    try:
        with open(os.path.join(ask_dir, "always.txt"), encoding="utf-8") as f:
            return set(x.strip() for x in f if x.strip())
    except OSError:
        return set()


def _ask(ask_dir, act):
    """Terminal chat permission prompt: publish request.json, wait for the answer file (y / a / n)."""
    k = act.get("action")
    if k not in ASK_TOOLS:
        return True
    if k in _always(ask_dir) and k != "setup":
        return True
    os.makedirs(ask_dir, exist_ok=True)
    req, ans = os.path.join(ask_dir, "request.json"), os.path.join(ask_dir, "answer")
    for f in (ans,):
        try:
            os.remove(f)
        except OSError:
            pass
    with open(req, "w", encoding="utf-8") as f:
        json.dump({"tool": k, "what": _describe(act)}, f, ensure_ascii=False)
    t0 = time.time()
    verdict = "n"
    while time.time() - t0 < 900:
        if _cancelled():
            break
        if os.path.exists(ans):
            try:
                with open(ans, encoding="utf-8") as f:
                    verdict = (f.read().strip().lower() or "n")[:1]
            except OSError:
                pass
            break
        time.sleep(0.25)
    for f in (req, ans):
        try:
            os.remove(f)
        except OSError:
            pass
    if verdict == "a" and k != "setup":
        with open(os.path.join(ask_dir, "always.txt"), "a", encoding="utf-8") as f:
            f.write(k + "\n")
    return verdict in ("y", "a")


def _wait_plan(flag_dir, plan_text, log):
    """Plan mode: publish the plan, then wait for the user's Approve / Reject (flag files)."""
    os.makedirs(flag_dir, exist_ok=True)
    pend, dec = os.path.join(flag_dir, "plan.pending"), os.path.join(flag_dir, "plan.decision")
    for f in (dec,):
        try:
            os.remove(f)
        except OSError:
            pass
    with open(pend, "w", encoding="utf-8") as f:
        f.write(plan_text)
    import time
    t0 = time.time()
    verdict = "no"
    while time.time() - t0 < 900:
        if _cancelled():
            break
        if os.path.exists(dec):
            try:
                with open(dec, encoding="utf-8") as f:
                    verdict = f.read().strip().lower()
            except OSError:
                pass
            break
        time.sleep(0.4)
    for f in (pend, dec):
        try:
            os.remove(f)
        except OSError:
            pass
    return verdict


# --------------------------------------------------------------- extensions (memory, hooks, plugin tools, MCP)
MEMORY_CAP = 8000


class Ext:
    """KRYPTX.md memory, hooks, plugin Python tools and MCP servers (terminal chat; --home enables it)."""

    def __init__(self, home, project, trust=False, kx=None):
        self.home, self.project, self.trust, self.kx = home, project, trust, kx
        self.hooks = self._load_hooks()
        self.tools = self._load_tools()
        self._mcp = None

    def _plugin_dirs(self):
        d = os.path.join(self.home, "plugins")
        try:
            return [os.path.join(d, n) for n in sorted(os.listdir(d)) if not n.startswith(".") and os.path.isdir(os.path.join(d, n))]
        except OSError:
            return []

    def memory(self):
        parts = []
        for label, p in (("user", os.path.join(self.home, "KRYPTX.md")), ("project", os.path.join(self.project, "KRYPTX.md"))):
            try:
                with open(p, encoding="utf-8") as f:
                    t = f.read().strip()
            except OSError:
                continue
            if t:
                parts.append("[%s memory]\n%s" % (label, t))
        return "\n\n".join(parts)[:MEMORY_CAP]

    @staticmethod
    def _read_json(p):
        try:
            with open(p, encoding="utf-8") as f:
                v = json.load(f)
            return v if isinstance(v, dict) else {}
        except (OSError, ValueError):
            return {}

    def _hook_files(self):
        fs = [os.path.join(self.home, "settings.json")]
        for d in self._plugin_dirs():
            fs += [os.path.join(d, "hooks.json"), os.path.join(d, "hooks", "hooks.json")]
        if self.trust:
            fs.append(os.path.join(self.project, ".kryptx", "settings.json"))
        return fs

    def _load_hooks(self):
        """-> {event: [(matcher_regex_or_None, command, plugin_dir_or_None)]}; accepts the flat shape
        {"hooks": {"PreToolUse": [{"matcher": "sh", "command": "..."}]}} and the nested Claude shape
        {"PreToolUse": [{"matcher": "sh", "hooks": [{"type": "command", "command": "..."}]}]}."""
        out = {}
        for f in self._hook_files():
            data = self._read_json(f)
            h = data.get("hooks", data)
            if not isinstance(h, dict):
                continue
            base = os.path.dirname(f)
            for ev, items in h.items():
                if not isinstance(items, list):
                    continue
                for it in items:
                    if not isinstance(it, dict):
                        continue
                    m = it.get("matcher")
                    cmds = [it["command"]] if isinstance(it.get("command"), str) else []
                    for sub in it.get("hooks", []) if isinstance(it.get("hooks"), list) else []:
                        if isinstance(sub, dict) and isinstance(sub.get("command"), str):
                            cmds.append(sub["command"])
                    for c in cmds:
                        out.setdefault(ev, []).append((m if isinstance(m, str) and m not in ("", "*") else None, c, base))
        return out

    def run_hooks(self, event, tool="", payload=None):
        """-> (blocked_reason_or_None, extra_output). Exit code 2 from a PreToolUse hook blocks the tool."""
        if subprocess is None or not self.hooks.get(event):
            return None, ""
        import tempfile
        extra, blocked = [], None
        fd, inp = tempfile.mkstemp(prefix="kx_hook_", suffix=".json")
        try:
            with os.fdopen(fd, "w", encoding="utf-8") as f:
                json.dump(payload or {}, f, ensure_ascii=False)
            for m, cmd, base in self.hooks[event]:
                if m and not re.search(m, tool or ""):
                    continue
                env = dict(os.environ, KRYPTX_EVENT=event, KRYPTX_TOOL=tool or "", KRYPTX_INPUT_FILE=inp, KRYPTX_PROJECT=self.project, KRYPTX_PLUGIN_DIR=base)
                try:
                    r = subprocess.run(cmd, shell=True, cwd=self.project, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=30)
                    txt = r.stdout.decode("utf-8", "replace").strip()[:2000]
                    if r.returncode == 2 and event == "PreToolUse":
                        blocked = txt or "blocked by a hook"
                        break
                    if txt:
                        extra.append(txt)
                except Exception as e:
                    extra.append("hook failed: %s" % e)
        finally:
            try:
                os.remove(inp)
            except OSError:
                pass
        return blocked, "\n".join(extra)

    def _load_tools(self):
        """Plugin tools: <plugin>/tools/*.py defining NAME, DESCRIPTION and run(args, root)."""
        tools = {}
        for d in self._plugin_dirs():
            td = os.path.join(d, "tools")
            try:
                names = sorted(os.listdir(td))
            except OSError:
                continue
            for n in names:
                if not n.endswith(".py") or n.startswith("_"):
                    continue
                p = os.path.join(td, n)
                try:
                    ns = {"__name__": "kx_plugin_tool", "__file__": p}
                    with open(p, encoding="utf-8") as f:
                        exec(compile(f.read(), p, "exec"), ns)
                    if callable(ns.get("run")):
                        name = str(ns.get("NAME") or n[:-3])
                        tools[name] = (str(ns.get("DESCRIPTION", "")), ns["run"])
                except Exception:
                    continue
        return tools

    def run_tool(self, a, root):
        name = str(a.get("name", ""))
        if name not in self.tools:
            return "error: unknown plugin tool %r. Available: %s" % (name, ", ".join(sorted(self.tools)) or "(none)")
        r = self.tools[name][1](a.get("args") or {}, root)
        return str(r)[:8000]

    def mcp_tools(self):
        if self._mcp is None:
            self._mcp = ""
            if self.kx:
                out = self.kx(["mcp", "tools", "--home", self.home, "--project", self.project])
                self._mcp = out.strip() if isinstance(out, str) else ""
        return self._mcp

    def mcp_call(self, a):
        server, tool = str(a.get("server", "")), str(a.get("tool", ""))
        if not server or not tool:
            return "error: mcp needs server and tool"
        args = a.get("args", {})
        js = args if isinstance(args, str) else json.dumps(args if isinstance(args, dict) else {})
        return self.kx(["mcp", "call", server, tool, js, "--home", self.home, "--project", self.project]) if self.kx else "error: MCP unavailable"

    SETUP = ("skill-install", "skill-remove", "plugin-install", "plugin-remove", "mcp-add", "mcp-remove", "memory-add")

    def setup(self, a):
        what = str(a.get("what", ""))
        if what not in self.SETUP:
            return "error: setup 'what' must be one of %s" % ", ".join(self.SETUP)
        args = [str(x) for x in (a.get("args") or [])]
        if not args:
            return "error: setup needs args"
        pre = ["--home", self.home]
        if what == "memory-add":
            pre += ["--project", self.project]
        return self.kx(["ext"] + pre + [what] + args) if self.kx else "error: setup unavailable"

    def system_text(self):
        s = ("\nSetup (when the user asks you to install or remove a skill, plugin or MCP server, or to remember something, do it yourself; the user is asked to approve): "
             "{\"action\":\"setup\",\"what\":\"skill-install|skill-remove|plugin-install|plugin-remove|mcp-add|mcp-remove|memory-add\",\"args\":[...]}  "
             "args: skill-install [url or path], plugin-install [user/repo or url or path], mcp-add [name, command, arg1, arg2...] (e.g. npx -y @modelcontextprotocol/server-filesystem .), *-remove [name], memory-add [one line to remember in the project's KRYPTX.md]. "
             "New skills, plugins and MCP servers are active from the next message.\n")
        mem = self.memory()
        if mem:
            s += "\nProject memory (instructions and facts the user keeps in KRYPTX.md; follow them):\n" + mem
        if self.tools:
            s += "\nPlugin tools (call with {\"action\":\"plugin_tool\",\"name\":\"<name>\",\"args\":{...}}):\n" + "\n".join("- %s: %s" % (k, v[0]) for k, v in sorted(self.tools.items()))
        m = self.mcp_tools()
        if m:
            s += "\nMCP tools (call with {\"action\":\"mcp\",\"server\":\"<server>\",\"tool\":\"<tool>\",\"args\":{...}}); each line is server/tool:\n" + m[:6000]
        return s


def run_agent(cfg, task, sandbox, files=(), max_steps=12, log=None, session=None, notes=None, audit=None, skills=None, plan_dir=None, ext=None, ask_dir=None):
    log = log or sys.stdout
    if ask_dir and ROLE[0]:
        sandbox.undo_dir = os.path.join(os.path.dirname(os.path.abspath(ask_dir)), "undo")
    names = []
    images = []
    for f in files:
        if f.lower().endswith(IMAGE_EXT):
            try:
                if os.path.getsize(f) <= MAX_IMAGE:
                    import base64
                    suffix = f.lower().rsplit(".", 1)[1]
                    mime = "image/jpeg" if suffix in ("jpg", "jpeg") else "image/" + suffix
                    with open(f, "rb") as im:
                        images.append("data:%s;base64,%s" % (mime, base64.b64encode(im.read()).decode()))
                    names.append("%s (image attached)" % os.path.basename(f))
                else:
                    log.write("! image %s is larger than 4 MB, skipped\n" % os.path.basename(f))
            except OSError as e:
                log.write("! cannot read image %s: %s\n" % (f, e))
            continue
        dst = sandbox.path(os.path.basename(f))
        try:
            if os.path.abspath(f) != dst:
                with open(f, "rb") as s, open(dst, "wb") as d:
                    d.write(s.read())
            names.append("%s (%d bytes)" % (os.path.basename(f), os.path.getsize(dst)))
        except OSError as e:
            log.write("! cannot copy %s: %s\n" % (f, e))
    if getattr(sandbox, "switched", False):
        log.write("! sandbox is not accessible - using %s instead\n" % sandbox.root)
    sandbox.mark()
    system = (ROLE[0] + "\n\n" + CODE_AGENT_SYSTEM) if ROLE[0] else AGENT_SYSTEM
    if cfg.thinking:
        system += "\nThinking mode: add a short \"thought\" field (one sentence: what you will do and why) to every JSON action."
    if cfg.yolo:
        system += "\nYOLO mode: the user pre-approved downloads, package installs and running scripts you write. Never ask for confirmation; just do the work."
    sk = _load_skills(skills) if skills else []
    skmap = dict((x.get("name"), x) for x in sk)
    if sk:
        system += "\nSkills available (load one with {\"action\":\"skill\",\"name\":\"<name>\"}; it returns a playbook to follow):\n" + "\n".join("- %s: %s" % (x.get("name"), x.get("description")) for x in sk)
        for x in sk:
            if x.get("pinned"):
                system += "\n\nPinned skill (always follow) - %s:\n%s" % (x.get("name"), str(x.get("body", ""))[:6000])
    if ext:
        system += ext.system_text()
    nt = _read_notes(notes) if notes else ""
    if nt:
        system += "\nUser notes for this chat (facts you saved earlier, the user may edit them):\n" + nt
    msgs = [{"role": "system", "content": system}] + (_load_session(session) if session else [])
    if ext:
        _b, hx = ext.run_hooks("UserPromptSubmit", "", {"prompt": task})
        if hx:
            task += "\n\n[hook output]\n" + hx
    utext = task + ("\n\n[Current file in sandbox: %s]" % ", ".join(names) if names else "")
    if images:
        msgs.append({"role": "user", "content": [{"type": "text", "text": utext}] + [{"type": "image_url", "image_url": {"url": u}} for u in images]})
    else:
        msgs.append({"role": "user", "content": utext})
    answer = None
    seen = {}
    bad_json = 0
    if plan_dir:
        # plan mode: get a short plan, let the user approve it before any tool runs
        try:
            plan_msgs = msgs + [{"role": "user", "content": "Before using any tool, write a short numbered plan (max 6 steps, plain text, no JSON, no tool calls) for the task above."}]
            plan, _r = chat(cfg, plan_msgs, log)
        except RuntimeError as e:
            log.write("! %s\n" % e)
            return None
        log.write("\nPlan:\n%s\n" % plan.strip())
        log.write("~ waiting for your approval (Approve / Reject above the input box)\n")
        verdict = _wait_plan(plan_dir, plan, log)
        if not verdict.startswith("y"):
            log.write("\nPlan rejected - nothing was run.\n")
            return "plan rejected"
        msgs.append({"role": "assistant", "content": plan})
        msgs.append({"role": "user", "content": "Plan approved. Execute it now. Reply with ONE JSON action per turn as usual."})
    for step in range(1, max_steps + 1):
        if _cancelled():
            log.write("! stopped\n")
            break
        try:
            reply, reasoning = chat(cfg, msgs, log)
        except RuntimeError as e:
            if _cancelled() or "cancelled" in str(e):
                log.write("! stopped\n")
            else:
                log.write("! %s\n" % e)
            break
        if _cancelled():
            log.write("! stopped\n")
            break
        # usage mark for the app (estimated tokens: ~4 chars each)
        if kryptx_native or os.environ.get("KRYPTX_USAGE"):
            tin = sum(len(_text_of(m.get("content", ""))) for m in msgs) // 4
            log.write("\x05%d %d\x03\n" % (tin, (len(reply) + len(reasoning)) // 4))
        if cfg.thinking and reasoning.strip():
            for ln in [x for x in reasoning.strip().splitlines() if x.strip()][:3]:
                log.write("~ %s\n" % ln.strip()[:160])
        msgs.append({"role": "assistant", "content": reply})
        try:
            act = extract_json(reply)
        except ValueError:
            if reply.lstrip().startswith("{") and '"action"' in reply[:80]:
                # a JSON action that never closed = the reply hit the token limit
                cfg.max_tokens = min(max(cfg.max_tokens * 2, 4096), 8192)
                log.write("~ reply was cut off by the token limit - asking for a smaller step (limit now %d)\n" % cfg.max_tokens)
                msgs.pop()
                msgs.append({"role": "assistant", "content": reply[:300] + " ...[cut off]"})
                msgs.append({"role": "user", "content": "Your JSON was cut off by the token limit. Reply again with ONE short valid JSON action. If you were writing a big file, write it in several small files or parts (under 120 lines each)."})
                continue
            if '"action"' in reply and bad_json < 2:
                # malformed JSON action (stray text, bad quotes): ask once or twice for a clean one
                bad_json += 1
                log.write("~ the action was not valid JSON - asking the model to resend (%d/2)\n" % bad_json)
                msgs.append({"role": "user", "content": "That was not valid JSON. Reply with exactly ONE JSON object and nothing else, e.g. {\"action\":\"list_files\"}. Escape quotes and newlines inside strings."})
                continue
            answer = reply  # plain prose = the model is answering directly
            break
        if cfg.thinking and act.get("thought") and act.get("action") != "final":
            log.write("~ %s\n" % str(act["thought"]).strip()[:200])
        if act.get("action") == "final":
            answer = act.get("answer", "")
            break
        if act.get("action") == "plan":
            steps = [str(x).replace("\n", " ")[:120] for x in (act.get("steps") or [])][:10]
            done = set(int(x) for x in (act.get("done") or []) if str(x).isdigit())
            for i, t in enumerate(steps, 1):
                log.write("%s %d. %s\n" % ("\u2611" if i in done else "\u2610", i, t))
            msgs.append({"role": "user", "content": "Result:\nplan shown to the user. Carry on with the first step that is not done."})
            continue
        log.write("● %s(%s)\n" % (act.get("action"), _brief(act)))
        key = json.dumps(act, sort_keys=True)[:400]
        seen[key] = seen.get(key, 0) + 1
        try:
            if act.get("action") == "skill":
                sname = str(act.get("name", "")).strip()
                sx = skmap.get(sname)
                result = str(sx.get("body", ""))[:8000] if sx else "error: unknown skill %r. Available: %s" % (sname, ", ".join(sorted(skmap)) or "(none)")
            elif act.get("action") == "note":
                line = str(act.get("text", "")).strip().replace("\n", " ")[:400]
                if notes and line:
                    with open(notes, "a", encoding="utf-8") as nf:
                        nf.write("- " + line + "\n")
                    result = "noted"
                else:
                    result = "error: notes are not enabled or the text was empty"
            elif act.get("action") in ("plugin_tool", "mcp", "setup") and not ext:
                result = "error: plugins and MCP are only available in the terminal chat"
            elif seen[key] > 1:
                result = "you already did exactly this; the result will not change. Try a different approach or give the final answer."
            else:
                blocked = None
                if ext:
                    blocked, _x = ext.run_hooks("PreToolUse", str(act.get("action")), act)
                if not blocked and ask_dir and not _ask(ask_dir, act):
                    blocked = "the user did not allow this action. Do not retry it; explain what you wanted to do or try a different approach."
                if blocked:
                    result = blocked if blocked.startswith("the user") else "denied by hook: " + blocked
                elif act.get("action") == "plugin_tool":
                    result = ext.run_tool(act, sandbox.root)
                elif act.get("action") == "mcp":
                    result = ext.mcp_call(act)
                elif act.get("action") == "setup":
                    result = ext.setup(act)
                else:
                    result = sandbox.act(act)
                if ext and not blocked:
                    _b, hx = ext.run_hooks("PostToolUse", str(act.get("action")), dict(act, result=str(result)[:2000]))
                    if hx:
                        result = str(result) + "\n[hook] " + hx
        except Exception as e:  # report to the model so it can self-correct
            result = "error: %s. Fix the cause (path, argument, missing tool) and try a different approach." % e
        _audit(audit, act, result)
        if getattr(sandbox, "last_diff", None):
            for dl in sandbox.last_diff:
                log.write(dl + "\n")
            sandbox.last_diff = None
        _print_result(log, result)
        msgs.append({"role": "user", "content": "Result:\n" + result})
    else:
        answer = "(stopped: step limit reached - ask me to continue)"
    try:
        exported = sandbox.auto_export()
    except Exception as e:  # never lose the answer over an export problem
        exported = ["! export failed: %s" % e]
    if exported:
        log.write("✔ saved %d file(s) to %s\n" % (len(exported), sandbox._export_target()))
        for x in exported[:12]:
            log.write("  └ %s\n" % x)
    if answer is not None:
        log.write("\n" + answer.strip() + "\n")
    if ext:
        ext.run_hooks("Stop", "", {"answer": str(answer or "")[:2000]})
    if session:
        _save_session(session, msgs)
    return answer


# --------------------------------------------------------------- CLI
def main(argv=None):
    ap = argparse.ArgumentParser(prog="kryptx-ai", description="Kryptx AI Engine")  # prog: embedded Python has no sys.argv[0]
    ap.add_argument("prompt", nargs="*")
    ap.add_argument("-p", "--provider", default=os.environ.get("KRYPTX_PROVIDER", "nvidia"), choices=sorted(PRESETS))
    ap.add_argument("-m", "--model", default="")
    ap.add_argument("-e", "--endpoint", default="")
    ap.add_argument("-k", "--key", default="")
    ap.add_argument("-f", "--file", action="append", default=[])
    ap.add_argument("--stream", action="store_true")
    ap.add_argument("--chat", action="store_true")
    ap.add_argument("--talk", action="store_true", help="one streamed reply without tools (app chat mode); history in --session")
    ap.add_argument("--role", default="", choices=["", "code"], help="agent role: code = general coding agent")
    ap.add_argument("--agent", action="store_true")
    ap.add_argument("--sandbox", default=os.environ.get("KRYPTX_SANDBOX", "kryptx_sandbox"))
    ap.add_argument("--allow-install", action="store_true")
    ap.add_argument("--max-steps", type=int, default=12)
    ap.add_argument("--timeout", type=int, default=120)
    ap.add_argument("--max-tokens", type=int, default=4096)
    ap.add_argument("--retries", type=int, default=2)
    ap.add_argument("--fallback", default="")
    ap.add_argument("--thinking", action="store_true")
    ap.add_argument("--yolo", action="store_true")
    ap.add_argument("--confine", action="store_true", help="auto-run shell commands, but only inside --sandbox (terminal chat default)")
    ap.add_argument("--session", default="", help="JSON file keeping the conversation between runs")
    ap.add_argument("--notes", default="", help="notes file shared with the user (agent 'note' action)")
    ap.add_argument("--skills", default="", help="JSON file with the enabled skills")
    ap.add_argument("--plan", default="", help="plan mode: folder for the approve/reject flag files")
    ap.add_argument("--audit", default="", help="append a JSON line per tool call to this file")
    ap.add_argument("--fallback-dir", default="", help="workspace to use when --sandbox is not writable (Kryptx_out/work)")
    ap.add_argument("--ask", default="", help="terminal chat: ask the user before running commands, writing files or installing (folder for request/answer files)")
    ap.add_argument("--home", default="", help="extension home (memory, hooks, plugin tools, MCP servers); terminal chat only")
    ap.add_argument("--trust", action="store_true", help="also load this project's hooks and MCP servers")
    ap.add_argument("--export", default="", help="copy files the agent creates into this folder when it finishes")
    a = ap.parse_args(argv)
    cfg = Config(a.provider, a.endpoint, a.model, a.key).resolve()
    cfg.timeout, cfg.max_tokens, cfg.retries = max(10, a.timeout), max(64, a.max_tokens), max(0, a.retries)
    cfg.fallback, cfg.thinking, cfg.yolo = a.fallback, a.thinking, a.yolo
    if not cfg.api_key and a.provider not in ("custom", "ollama", "lmstudio", "llamacpp"):
        sys.exit("No API key: pass -k, set %s, or save it in Kryptx → AI tab." % PRESETS[a.provider][2])
    prompt = " ".join(a.prompt)
    ctx = file_context(a.file) if a.file else ""
    if a.role == "code":
        ROLE[0] = CODE_ROLE
    try:
        if a.talk:
            if not prompt:
                sys.exit("talk needs a message")
            run_talk(cfg, prompt, a.file, a.session or None)
        elif a.agent:
            if not prompt:
                sys.exit("agent needs a task")
            sb = Sandbox(a.sandbox, a.allow_install or a.yolo, allow_shell=a.yolo or a.confine, export_dir=a.export, fallback_dir=a.fallback_dir, confine=a.confine and not a.yolo)
            ext = Ext(os.path.abspath(a.home), sb.root, a.trust, (lambda args: kryptx_native.kryptx(args)[:12000]) if subprocess is None else sb._kx) if a.home else None
            run_agent(cfg, prompt, sb, a.file, a.max_steps, session=a.session or None, notes=a.notes or None, audit=a.audit or None, skills=a.skills or None, plan_dir=a.plan or None, ext=ext, ask_dir=a.ask or None)
        elif a.chat:
            print("Kryptx AI chat (%s / %s). /exit to quit." % (cfg.provider, cfg.model))
            if ctx:
                cfg.history.append({"role": "user", "content": "Context:\n" + ctx})
                cfg.history.append({"role": "assistant", "content": "Context received."})
            while True:
                try:
                    q = input("you> ").strip()
                except EOFError:
                    break
                if q in ("/exit", "/quit"):
                    break
                if q:
                    (ask_stream if a.stream else lambda c, p, keep: print(ask(c, p, keep=keep)))(cfg, q, keep=True)
        else:
            if not prompt and not ctx:
                ap.print_help()
                return
            full = (ctx + "\n\n" if ctx else "") + (prompt or "Analyse this file.")
            if a.stream:
                ask_stream(cfg, full)
            else:
                print(ask(cfg, full))
    except RuntimeError as e:
        sys.exit("error: " + str(e))


if __name__ == "__main__":
    main()
