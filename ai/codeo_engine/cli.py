"""Codeo engine: cli."""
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
from codeo_engine.agent import run_agent
from codeo_engine.core import Config, PRESETS, ask, ask_stream, file_context
from codeo_engine.ext import Ext
from codeo_engine.prompts import CODE_ROLE, ROLE
from codeo_engine.sandbox import Sandbox
from codeo_engine.session import ASK_ONLY
from codeo_engine.subagent import run_sub, sub_action
from codeo_engine.talk import run_talk


# --------------------------------------------------------------- CLI
def main(argv=None):
    ap = argparse.ArgumentParser(prog="codeo-ai", description="Codeo AI Engine")  # prog: embedded Python has no sys.argv[0]
    ap.add_argument("prompt", nargs="*")
    ap.add_argument("-p", "--provider", default=os.environ.get("CODEO_PROVIDER", "nvidia"), choices=sorted(PRESETS))
    ap.add_argument("-m", "--model", default="")
    ap.add_argument("-e", "--endpoint", default="")
    ap.add_argument("-k", "--key", default="")
    ap.add_argument("-f", "--file", action="append", default=[])
    ap.add_argument("--stream", action="store_true")
    ap.add_argument("--chat", action="store_true")
    ap.add_argument("--talk", action="store_true", help="one streamed reply without tools (app chat mode); history in --session")
    ap.add_argument("--role", default="", choices=["", "code"], help="agent role: code = general coding agent")
    ap.add_argument("--agent", action="store_true")
    ap.add_argument("--sandbox", default=os.environ.get("CODEO_SANDBOX", "codeo_sandbox"))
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
    ap.add_argument("--fallback-dir", default="", help="workspace to use when --sandbox is not writable (Codeo_out/work)")
    ap.add_argument("--ask", default="", help="terminal chat: ask the user before running commands, writing files or installing (folder for request/answer files)")
    ap.add_argument("--home", default="", help="extension home (memory, hooks, plugin tools, MCP servers); terminal chat only")
    ap.add_argument("--trust", action="store_true", help="also load this project's hooks and MCP servers")
    ap.add_argument("--sub", default="", help="run one helper agent (researcher, reviewer, tester, planner) on the prompt and print its report")
    ap.add_argument("--ask-tools", default="", help="comma list: only these tools ask permission (review mode)")
    ap.add_argument("--tool-server", action="store_true", help="read one JSON action per stdin line, answer one JSON line each (used by the Rust engine)")
    ap.add_argument("--undo-dir", default="", help="where file backups for Undo are kept")
    ap.add_argument("--tool-json", default="", help="run one agent action given as JSON in the sandbox and print the result (used by the Rust engine)")
    ap.add_argument("--export", default="", help="copy files the agent creates into this folder when it finishes")
    a = ap.parse_args(argv)
    cfg = Config(a.provider, a.endpoint, a.model, a.key).resolve()
    cfg.timeout, cfg.max_tokens, cfg.retries = max(10, a.timeout), max(64, a.max_tokens), max(0, a.retries)
    cfg.fallback, cfg.thinking, cfg.yolo = a.fallback, a.thinking, a.yolo
    if not cfg.api_key and not a.tool_server and not (a.tool_json and not a.tool_json.startswith('{"action":"agent')) and a.provider not in ("custom", "ollama", "lmstudio", "llamacpp"):
        sys.exit("No API key: pass -k, set %s, or save it in Codeo → AI tab." % PRESETS[a.provider][2])
    prompt = " ".join(a.prompt)
    ctx = file_context(a.file) if a.file else ""
    if a.role == "code":
        ROLE[0] = CODE_ROLE
    try:
        if a.tool_server:
            sb = Sandbox(a.sandbox, a.allow_install or a.yolo, allow_shell=a.yolo or a.confine, export_dir=a.export, fallback_dir=a.fallback_dir, confine=a.confine and not a.yolo)
            sb.undo_dir = a.undo_dir
            sb.mark()
            for line in sys.stdin:
                try:
                    req = json.loads(line)
                except ValueError:
                    continue
                if req.get("finish"):
                    try:
                        ex = sb.auto_export()
                    except Exception as e:  # never lose the answer over an export problem
                        ex = ["! export failed: %s" % e]
                    out = {"exported": ex, "target": sb._export_target() if ex else ""}
                else:
                    try:
                        res = sb.act(req.get("act") or {})
                    except Exception as e:
                        res = "error: %s. Fix the cause (path, argument, missing tool) and try a different approach." % e
                    out = {"result": str(res), "diff": sb.last_diff, "root": sb.root, "switched": bool(getattr(sb, "switched", False))}
                    sb.last_diff = None
                sys.stdout.write(json.dumps(out, ensure_ascii=False) + "\n")
                sys.stdout.flush()
        elif a.tool_json:
            sb = Sandbox(a.sandbox, a.allow_install or a.yolo, allow_shell=a.yolo or a.confine, export_dir=a.export, fallback_dir=a.fallback_dir, confine=a.confine and not a.yolo)
            act = json.loads(a.tool_json)
            if act.get("action") in ("agent", "agents"):
                print(sub_action(cfg, act, sb))
            else:
                print(sb.act(act))
                for dl in (sb.last_diff or []):
                    print(dl)
        elif a.sub:
            if not prompt:
                sys.exit("--sub needs a task")
            sb = Sandbox(a.sandbox, False, allow_shell=a.yolo or a.confine, fallback_dir=a.fallback_dir, confine=a.confine and not a.yolo)
            print(run_sub(cfg, a.sub, prompt, sb, a.max_steps if a.max_steps != 12 else 8))
        elif a.talk:
            if not prompt:
                sys.exit("talk needs a message")
            run_talk(cfg, prompt, a.file, a.session or None)
        elif a.agent:
            if not prompt:
                sys.exit("agent needs a task")
            sb = Sandbox(a.sandbox, a.allow_install or a.yolo, allow_shell=a.yolo or a.confine, export_dir=a.export, fallback_dir=a.fallback_dir, confine=a.confine and not a.yolo)
            ext = Ext(os.path.abspath(a.home), sb.root, a.trust, (lambda args: codeo_native.codeo(args)[:12000]) if subprocess is None else sb._kx) if a.home else None
            if a.ask_tools:
                ASK_ONLY[:] = [x.strip() for x in a.ask_tools.split(",") if x.strip()]
            run_agent(cfg, prompt, sb, a.file, a.max_steps, session=a.session or None, notes=a.notes or None, audit=a.audit or None, skills=a.skills or None, plan_dir=a.plan or None, ext=ext, ask_dir=a.ask or None)
        elif a.chat:
            print("Codeo AI chat (%s / %s). /exit to quit." % (cfg.provider, cfg.model))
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
