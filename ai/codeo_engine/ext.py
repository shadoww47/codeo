"""Codeo engine: ext."""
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
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass, field

try:
    import codeo_native  # provided by the Rust host inside the embedded interpreter
except ImportError:
    codeo_native = None
# --- end header ---


# --------------------------------------------------------------- extensions (memory, hooks, plugin tools, MCP)
MEMORY_CAP = 8000


class Ext:
    """CODEO.md memory, hooks, plugin Python tools and MCP servers (terminal chat; --home enables it)."""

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
        for label, p in (("user", os.path.join(self.home, "CODEO.md")), ("project", os.path.join(self.project, "CODEO.md"))):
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
            fs.append(os.path.join(self.project, ".codeo", "settings.json"))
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
                env = dict(os.environ, CODEO_EVENT=event, CODEO_TOOL=tool or "", CODEO_INPUT_FILE=inp, CODEO_PROJECT=self.project, CODEO_PLUGIN_DIR=base)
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
             "args: skill-install [url or path], plugin-install [user/repo or url or path], mcp-add [name, command, arg1, arg2...] (e.g. npx -y @modelcontextprotocol/server-filesystem .), *-remove [name], memory-add [one line to remember in the project's CODEO.md]. "
             "New skills, plugins and MCP servers are active from the next message.\n")
        mem = self.memory()
        if mem:
            s += "\nProject memory (instructions and facts the user keeps in CODEO.md; follow them):\n" + mem
        if self.tools:
            s += "\nPlugin tools (call with {\"action\":\"plugin_tool\",\"name\":\"<name>\",\"args\":{...}}):\n" + "\n".join("- %s: %s" % (k, v[0]) for k, v in sorted(self.tools.items()))
        m = self.mcp_tools()
        if m:
            s += "\nMCP tools (call with {\"action\":\"mcp\",\"server\":\"<server>\",\"tool\":\"<tool>\",\"args\":{...}}); each line is server/tool:\n" + m[:6000]
        return s
