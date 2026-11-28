#!/usr/bin/env python3
"""Kryptx AI Engine v1.0 - zero-dependency (standard library only).

Usage
  ai_engine.py "prompt"                       one-shot answer
  ai_engine.py --stream "prompt"              live SSE streaming
  ai_engine.py --chat                         interactive chat
  ai_engine.py -f script.lua "explain this"   attach file context (.lua/.smali/report.json ...)
  ai_engine.py --agent -f x.lua "decrypt it"  agent: writes + runs scripts in the sandbox folder

Agent safety: every file operation is confined to the sandbox directory
(KRYPTX_SANDBOX, default ./kryptx_sandbox); scripts run with a timeout and
capped output; package installs need --allow-install (or an interactive y).
"""
import argparse
import json
import os
import re
import io
import sys
try:
    import subprocess
except ImportError:  # embedded RustPython has no subprocess
    subprocess = None
import urllib.error
import urllib.request
from dataclasses import dataclass, field

PRESETS = {
    "nvidia": ("https://integrate.api.nvidia.com/v1/chat/completions", "meta/llama-3.3-70b-instruct", "NVIDIA_API_KEY"),
    "groq": ("https://api.groq.com/openai/v1/chat/completions", "llama-3.3-70b-versatile", "GROQ_API_KEY"),
    "openrouter": ("https://openrouter.ai/api/v1/chat/completions", "meta-llama/llama-3.3-70b-instruct", "OPENROUTER_API_KEY"),
    "openai": ("https://api.openai.com/v1/chat/completions", "gpt-4o-mini", "OPENAI_API_KEY"),
    "custom": ("http://127.0.0.1:11434/v1/chat/completions", "llama3", "KRYPTX_API_KEY"),
}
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
    max_tokens: int = 2048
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
    try:
        import kryptx_native  # provided by the Rust host (ureq + rustls)
        for line in kryptx_native.http_post(json.dumps({"url": cfg.endpoint, "headers": _headers(cfg), "body": body.decode()}), stream):
            yield line
        return
    except ImportError:
        pass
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


def _payload(cfg, messages, stream):
    return {"model": cfg.model, "messages": messages, "temperature": cfg.temperature,
            "max_tokens": cfg.max_tokens, "stream": stream}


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


def ask_stream(cfg, prompt, system=SYSTEM, keep=False, out=sys.stdout):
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
        cfg.history += [{"role": "user", "content": prompt}, {"role": "assistant", "content": text}]
    return text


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


# --------------------------------------------------------------- agent sandbox
AGENT_SYSTEM = SYSTEM + """

You are in AGENT mode inside a private sandbox folder. Reply with EXACTLY ONE JSON object per turn, no prose:
{"action":"write_file","name":"decode.py","content":"..."}
{"action":"run_python","name":"decode.py"}
{"action":"read_file","name":"out.lua"}
{"action":"list_files"}
{"action":"kryptx","args":["decrypt","input.lua","--auto"]}      (Rust engines: decrypt|deobf|inspect|encrypt)
{"action":"install","package":"pycryptodome"}                    (needs user approval)
{"action":"final","answer":"summary for the user, mention output file names"}
Input files are copied into the sandbox. Write decoded output to files, never print huge data.
Prefer the built-in `kryptx` engines first; write a Python script only for custom schemes."""

KRYPTX_SUBCMDS = {"decrypt", "deobf", "inspect", "encrypt"}


class Sandbox:
    def __init__(self, root, allow_install=False, timeout=30):
        self.root = os.path.abspath(root)
        os.makedirs(self.root, exist_ok=True)
        self.allow_install, self.timeout = allow_install, timeout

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

    def _run(self, argv):
        env = dict(os.environ)
        env["PYTHONPATH"] = os.path.join(self.root, "pkgs")
        try:
            r = subprocess.run(argv, cwd=self.root, capture_output=True, timeout=self.timeout, env=env)
            return ("exit %d\n" % r.returncode + (r.stdout + r.stderr).decode("utf-8", "replace"))[:4000]
        except subprocess.TimeoutExpired:
            return "timeout after %ds" % self.timeout

    def act(self, a):
        k = a.get("action")
        if k == "write_file":
            with open(self.path(a["name"]), "w", encoding="utf-8") as f:
                f.write(a.get("content", ""))
            return "wrote %s (%d chars)" % (a["name"], len(a.get("content", "")))
        if k == "read_file":
            with open(self.path(a["name"]), "rb") as f:
                return f.read(6000).decode("utf-8", "replace")
        if k == "list_files":
            return "\n".join(sorted(os.listdir(self.root))) or "(empty)"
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
            if subprocess is None:  # embedded: call the Rust engines directly
                import kryptx_native
                os.chdir(self.root)
                return kryptx_native.kryptx(args)[:4000]
            return self._run([os.environ.get("KRYPTX_BIN", "kryptx")] + args)
        if k == "install":
            pkg = str(a.get("package", ""))
            if not re.fullmatch(r"[A-Za-z0-9._-]{1,60}", pkg):
                return "denied: bad package name"
            ok = self.allow_install
            if not ok and sys.stdin and sys.stdin.isatty():
                ok = input("AI wants to install %r into the sandbox. Allow? [y/N] " % pkg).strip().lower() == "y"
            if not ok:
                return "denied: install needs approval (run with --allow-install)"
            if subprocess is None:
                return "install unavailable in the embedded interpreter; use Termux (export runner) for extra packages"
            return self._run([sys.executable or "python3", "-m", "pip", "install", "--target", os.path.join(self.root, "pkgs"), pkg])
        return "unknown action %r" % k


def extract_json(text):
    m = re.search(r"\{.*\}", text, re.S)
    if not m:
        raise ValueError("no JSON object in reply")
    return json.loads(m.group(0))


def run_agent(cfg, task, sandbox, files=(), max_steps=8, log=sys.stdout):
    for f in files:
        try:
            with open(f, "rb") as s, open(sandbox.path(os.path.basename(f)), "wb") as d:
                d.write(s.read())
        except OSError as e:
            log.write("! cannot copy %s: %s\n" % (f, e))
    msgs = [{"role": "system", "content": AGENT_SYSTEM},
            {"role": "user", "content": "Task: %s\nFiles in sandbox: %s" % (task, ", ".join(os.path.basename(f) for f in files) or "none")}]
    for step in range(1, max_steps + 1):
        raw = "".join(_post(cfg, _payload(cfg, msgs, False), False))
        reply = json.loads(raw)["choices"][0]["message"]["content"]
        msgs.append({"role": "assistant", "content": reply})
        try:
            act = extract_json(reply)
        except ValueError as e:
            msgs.append({"role": "user", "content": "Invalid: %s. Reply with one JSON object." % e})
            continue
        if act.get("action") == "final":
            log.write("\n[agent] done in %d step(s)\n%s\n" % (step, act.get("answer", "")))
            return act.get("answer", "")
        log.write("[agent %d] %s %s\n" % (step, act.get("action"), act.get("name") or act.get("args") or act.get("package") or ""))
        try:
            result = sandbox.act(act)
        except Exception as e:  # report to the model so it can self-correct
            result = "error: %s" % e
        log.write("    → %s\n" % result.replace("\n", "\n      ")[:600])
        msgs.append({"role": "user", "content": "Result:\n" + result})
    log.write("[agent] stopped: step limit reached\n")
    return ""


# --------------------------------------------------------------- CLI
def main(argv=None):
    ap = argparse.ArgumentParser(description="Kryptx AI Engine")
    ap.add_argument("prompt", nargs="*")
    ap.add_argument("-p", "--provider", default=os.environ.get("KRYPTX_PROVIDER", "nvidia"), choices=sorted(PRESETS))
    ap.add_argument("-m", "--model", default="")
    ap.add_argument("-e", "--endpoint", default="")
    ap.add_argument("-k", "--key", default="")
    ap.add_argument("-f", "--file", action="append", default=[])
    ap.add_argument("--stream", action="store_true")
    ap.add_argument("--chat", action="store_true")
    ap.add_argument("--agent", action="store_true")
    ap.add_argument("--sandbox", default=os.environ.get("KRYPTX_SANDBOX", "kryptx_sandbox"))
    ap.add_argument("--allow-install", action="store_true")
    ap.add_argument("--max-steps", type=int, default=8)
    a = ap.parse_args(argv)
    cfg = Config(a.provider, a.endpoint, a.model, a.key).resolve()
    if not cfg.api_key and a.provider != "custom":
        sys.exit("No API key: pass -k, set %s, or save it in Kryptx → AI tab." % PRESETS[a.provider][2])
    prompt = " ".join(a.prompt)
    ctx = file_context(a.file) if a.file else ""
    try:
        if a.agent:
            if not prompt:
                sys.exit("agent needs a task")
            run_agent(cfg, prompt, Sandbox(a.sandbox, a.allow_install), a.file, a.max_steps)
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
