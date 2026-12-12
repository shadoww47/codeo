"""Codeo engine: core."""
# --- stdlib header ---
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
import platform
import shlex
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass, field

try:
    import codeo_native  # provided by the Rust host inside the embedded interpreter
except ImportError:
    codeo_native = None
# --- end header ---


_TIMEOUT = [120]


def _native(req, stream):
    r = json.loads(codeo_native.http_post(json.dumps(dict(req, stream=stream, timeout=_TIMEOUT[0]))))
    if "error" in r:
        raise RuntimeError(r["error"])
    return r["lines"]


_CORE_STATE = {"ok": None, "exe": None}


def core_call(op, payload, timeout=20):
    """Ask the Rust helper (`codeo core <op>`, JSON in and out). Returns None when the helper is missing,
    too old or fails, so every caller keeps a working Python path."""
    st = _CORE_STATE
    if subprocess is None or st["ok"] is False or os.environ.get("CODEO_NO_CORE"):
        return None
    try:
        if st["exe"] is None:
            exe = os.environ.get("CODEO_BIN", "codeo")
            if not os.path.isabs(exe):
                exe = shutil.which(exe) or ""
            st["exe"] = exe if exe and os.path.exists(exe) else ""
        if not st["exe"]:
            st["ok"] = False
            return None
        p = subprocess.run([st["exe"], "core", op], input=json.dumps(payload).encode("utf-8"), capture_output=True, timeout=timeout)
        if p.returncode != 0:
            if st["ok"] is None:
                st["ok"] = False  # an older binary without the core command
            return None
        r = json.loads(p.stdout.decode("utf-8", "replace"))
        st["ok"] = True
        return r if isinstance(r, dict) else None
    except Exception:
        return None


def _cancelled():
    """True when the app's Stop button was pressed (embedded interpreter only)."""
    cf = os.environ.get("CODEO_CANCEL_FILE")  # set when the engine runs inside Termux: the app drops this file
    if cf and os.path.exists(cf):
        return True
    try:
        return bool(codeo_native and codeo_native.cancelled(""))
    except Exception:
        return False


PRESETS = {
    "nvidia": ("https://integrate.api.nvidia.com/v1/chat/completions", "meta/llama-3.3-70b-instruct", "NVIDIA_API_KEY"),
    "groq": ("https://api.groq.com/openai/v1/chat/completions", "llama-3.3-70b-versatile", "GROQ_API_KEY"),
    "openrouter": ("https://openrouter.ai/api/v1/chat/completions", "meta-llama/llama-3.3-70b-instruct", "OPENROUTER_API_KEY"),
    "openai": ("https://api.openai.com/v1/chat/completions", "gpt-4o-mini", "OPENAI_API_KEY"),
    "apinex": ("https://apinex.bond/v1/chat/completions", "gpt-4o-mini", "APINEX_API_KEY"),
    "custom": ("http://127.0.0.1:11434/v1/chat/completions", "llama3", "CODEO_API_KEY"),
    # local / offline models running on the phone (Termux) or your LAN - no key needed
    "ollama": ("http://127.0.0.1:11434/v1/chat/completions", "llama3.2", "CODEO_API_KEY"),
    "lmstudio": ("http://127.0.0.1:1234/v1/chat/completions", "local-model", "CODEO_API_KEY"),
    "llamacpp": ("http://127.0.0.1:8080/v1/chat/completions", "local", "CODEO_API_KEY"),
}
IMAGE_EXT = (".png", ".jpg", ".jpeg", ".webp")
MAX_IMAGE = 4 * 1024 * 1024
SYSTEM = ("You are Codeo AI, an expert in Lua reverse engineering, deobfuscation, encryption/decryption schemes "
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
        self.api_key = self.api_key or os.environ.get(env, "") or os.environ.get("CODEO_API_KEY", "")
        return self


# --------------------------------------------------------------- transport
def _headers(cfg):
    h = {"Content-Type": "application/json", "Accept": "application/json", "User-Agent": "codeo-ai/1.0"}
    if cfg.api_key:
        h["Authorization"] = "Bearer " + cfg.api_key
    return h


def _post(cfg, payload, stream):
    """Yield raw response lines. Uses the Rust-provided `codeo_native` HTTP
    bridge when running inside the embedded RustPython (no `ssl` there)."""
    body = json.dumps(payload).encode()
    if codeo_native:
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
    if codeo_native:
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
