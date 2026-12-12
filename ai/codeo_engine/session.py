"""Codeo engine: session."""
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
from codeo_engine.core import _cancelled, core_call
from codeo_engine.gitops import git_is_readonly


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
    if k == "codeo":
        return " ".join(str(x) for x in act.get("args", []))
    if k == "sh" and act.get("cmd"):
        return " ⏎ ".join(str(act["cmd"]).strip().splitlines())[:400]  # the app shows the start and expands on tap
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


def _runs_commands(act):
    """Only the tester helper runs commands; the others just read."""
    jobs = act.get("jobs") if act.get("action") == "agents" else [act]
    return any(isinstance(j, dict) and j.get("role") == "tester" for j in (jobs or []))


ASK_TOOLS = ("sh", "write_file", "edit_file", "run_python", "install", "download", "unzip", "export", "setup", "mcp", "plugin_tool", "git", "pr", "agent", "agents", "run_binary", "install_tool")


def _describe(act):
    k = act.get("action")
    if k == "sh":
        return str(act.get("cmd", ""))[:300]
    if k == "write_file":
        c = str(act.get("content", ""))
        return "%s (%d lines)" % (act.get("name"), c.count("\n") + 1)
    if k == "edit_file":
        return "%s (replace %d chars with %d)" % (act.get("name"), len(str(act.get("old", ""))), len(str(act.get("new", ""))))
    if k in ("run_python", "unzip", "export"):
        return str(act.get("name") or act.get("names") or "")
    if k == "run_binary":
        return "run the program %s" % act.get("name")
    if k == "install_tool":
        return "copy %s into the Termux home (~/.codeo/bin/%s)" % (act.get("name"), act.get("as"))
    if k in ("agent", "agents"):
        return "start a helper that runs commands (tests)"
    if k == "git":
        return "git " + " ".join(str(x) for x in act.get("args", []))[:250]
    if k == "pr":
        return "open a pull request: %s" % str(act.get("title", ""))[:120]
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


ASK_ONLY = []   # when not empty, only these tools ask permission (review mode: write_file, edit_file)


def _preview(sandbox, act):
    """What a file change would do, as +/- lines for the permission card."""
    k = act.get("action")
    try:
        if k == "write_file":
            new = str(act.get("content", ""))
            p = sandbox.path(str(act.get("name", "")))
            if os.path.isfile(p):
                import difflib
                with open(p, encoding="utf-8", errors="replace") as f:
                    old = f.read(400000)
                d = list(difflib.unified_diff(old.splitlines(), new.splitlines(), lineterm="", n=2))[2:]
                return "\n".join(d[:60]) if d else "(no change)"
            return "\n".join("+" + ln for ln in new.splitlines()[:40])
        if k == "edit_file":
            old, new = str(act.get("old", "")), str(act.get("new", ""))
            return "\n".join(["-" + ln for ln in old.splitlines()[:25]] + ["+" + ln for ln in new.splitlines()[:25]])
    except Exception:
        return ""
    return ""


def _ask(ask_dir, act, preview=""):
    """Terminal chat permission prompt: publish request.json, wait for the answer file (y / a / n)."""
    k = act.get("action")
    if k not in ASK_TOOLS or (ASK_ONLY and k not in ASK_ONLY) or (k == "git" and git_is_readonly(act)) or (k in ("agent", "agents") and not _runs_commands(act)):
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
        json.dump({"tool": k, "what": _describe(act), "preview": preview[:4000]}, f, ensure_ascii=False)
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


# --------------------------------------------------------------- context budget (speed and cost)
KEEP_RECENT = 8
OLD_RESULT_CHARS = 500
OLD_ACTION_CHARS = 400


def _clip(text, n):
    return text if len(text) <= n else text[:n] + " ...[trimmed %d chars to save context]" % (len(text) - n)


def trim_context(msgs, budget=48000):
    """A copy of the conversation that fits a budget: the system prompt, the task and the last
    KEEP_RECENT messages stay whole; older tool results and big file writes are shortened.
    The saved session keeps the full text, only what is sent to the model shrinks."""
    total = sum(len(_text_of(m.get("content", ""))) for m in msgs)
    if total <= budget or len(msgs) <= KEEP_RECENT + 2:
        return msgs
    fast = core_call("trim_context", {"messages": msgs, "budget": budget, "keep_recent": KEEP_RECENT, "old_result": OLD_RESULT_CHARS, "old_action": OLD_ACTION_CHARS})
    if fast and fast.get("ok") and isinstance(fast.get("messages"), list) and len(fast["messages"]) == len(msgs):
        return fast["messages"]
    out = []
    cut = len(msgs) - KEEP_RECENT
    for i, m in enumerate(msgs):
        c = m.get("content", "")
        if i >= 2 and i < cut and isinstance(c, str):
            if m.get("role") == "user" and c.startswith("Result:"):
                m = dict(m, content=_clip(c, OLD_RESULT_CHARS))
            elif m.get("role") == "assistant" and len(c) > OLD_ACTION_CHARS:
                m = dict(m, content=_clip(c, OLD_ACTION_CHARS))
        out.append(m)
    return out


def is_failure(result):
    """True when a tool result looks like a failed command or an error."""
    r = str(result).lstrip()[:200].lower()
    if r.startswith("exit "):
        return not r.startswith("exit 0")
    return r.startswith(("error", "denied", "timeout", "unknown action"))
