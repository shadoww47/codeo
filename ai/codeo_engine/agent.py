"""Codeo engine: agent."""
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
from codeo_engine.core import IMAGE_EXT, MAX_IMAGE, _cancelled, chat
from codeo_engine.prompts import AGENT_SYSTEM, CODE_AGENT_SYSTEM, ROLE
from codeo_engine.subagent import sub_action
from codeo_engine.session import _ask, _preview, _audit, _brief, _load_session, _load_skills, _print_result, _read_notes, _save_session, _text_of, _wait_plan, extract_json, trim_context, is_failure


def _shared_storage(path):
    p = os.path.abspath(path or "")
    return p.startswith(("/storage/", "/sdcard", "/mnt/sdcard", "/mnt/user/", "/data/media"))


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
    if _shared_storage(sandbox.root):
        system += "\nEnvironment: the project folder is on shared phone storage, which Android mounts as non-executable. Programs placed here (downloaded or compiled) cannot be run directly and chmod does not help: use an interpreter (python3 x.py, lua x.lua), run_binary for ARM64 programs, or install_tool in YOLO mode. Do not retry a command that failed with exit 126."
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
    dups = 0           # "already did this" replies in a row
    MAX_FAILS = 8      # tool failures in a row before the run stops itself
    fails = 0          # tool failures in a row
    changed = False    # files were written or edited
    verified = False   # something was run after the last change
    nudged = False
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
            reply, reasoning = chat(cfg, trim_context(msgs), log)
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
        if codeo_native or os.environ.get("CODEO_USAGE"):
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
            if ROLE[0] and changed and not verified and not nudged and sandbox.allow_shell:
                nudged = True
                log.write("~ checking the work before finishing\n")
                msgs.append({"role": "user", "content": "Before you finish: you changed files but have not run anything since. Run the program or the tests now to check them (fix what fails), then send the final answer."})
                continue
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
            elif act.get("action") in ("agent", "agents"):
                result = sub_action(cfg, act, sandbox, log)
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
                dups += 1
                if dups >= 3:
                    answer = "(stopped: I kept repeating the same action, so I ended the run. Tell me what to change, or ask me to continue with a different approach.)"
                    _print_result(log, result)
                    break
            else:
                dups = 0
                blocked = None
                if ext:
                    blocked, _x = ext.run_hooks("PreToolUse", str(act.get("action")), act)
                if not blocked and ask_dir and not _ask(ask_dir, act, _preview(sandbox, act)):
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
        kind = act.get("action")
        if kind in ("write_file", "edit_file") and not is_failure(result):
            changed, verified = True, False
        elif kind in ("run_python", "sh") and not is_failure(result):
            verified = True
        if is_failure(result):
            fails += 1
            if fails == 3:
                result = str(result) + "\n[3 failures in a row. Stop repeating the same approach: re-read the error, check your assumptions (paths, versions, missing tools) and try something different.]"
            elif fails >= 6:
                result = str(result) + "\n[6 failures in a row. If you cannot make progress, give the final answer explaining what blocks you.]"
            if fails >= MAX_FAILS:
                _print_result(log, result)
                first = str(result).strip().splitlines()[0][:160] if str(result).strip() else "unknown error"
                answer = "(stopped: %d failures in a row, so I ended the run instead of repeating it. Last problem: %s. Tell me what to change, or ask me to continue with a different approach.)" % (fails, first)
                _audit(audit, act, result)
                break
        else:
            fails = 0
        _audit(audit, act, result)
        if getattr(sandbox, "last_diff", None):
            for dl in sandbox.last_diff:
                log.write(dl + "\n")
            sandbox.last_diff = None
        _print_result(log, result)
        msgs.append({"role": "user", "content": "Result:\n" + result})
        if session:
            _save_session(session, msgs)  # saved every step, so a crash or a killed app loses at most one step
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
