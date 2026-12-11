"""Codeo engine: sub-agents (small helper agents with their own context and a limited set of tools)."""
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
from codeo_engine.core import _cancelled, chat
from codeo_engine.session import extract_json, is_failure

READ_TOOLS = ("read_file", "list_files", "search", "find", "grep", "project_map")

# role -> (what it does, tools it may use besides final)
SUB_ROLES = {
    "researcher": ("Find facts on the web and in the project, then report them with sources (URLs or file paths). Do not change any file.", READ_TOOLS + ("web_search", "fetch_url")),
    "reviewer": ("Review the code or the changes: bugs, risky logic, missing checks, unclear names. List concrete problems with file and line, most serious first. Do not change any file.", READ_TOOLS + ("git",)),
    "tester": ("Run the project's tests or the program, read the failures and report exactly what fails and the most likely cause. Do not edit files.", READ_TOOLS + ("sh", "run_python")),
    "planner": ("Study the project and the task, then give a short numbered plan (max 8 steps) naming the files to touch. Do not change any file.", READ_TOOLS),
}

SUB_SYSTEM = """You are a Codeo helper agent ({role}). {job}
You work in the user's project folder. Each turn reply with EXACTLY ONE JSON object and nothing else. Tools you may use:
{tools}
When done, reply {{"action":"final","answer":"your report"}}. The report must be short, specific and in plain Markdown: findings first, then what you checked. You have at most {steps} steps."""

TOOL_DOC = {
    "read_file": '{"action":"read_file","name":"x","start":1,"end":80}  (start and end are optional)',
    "list_files": '{"action":"list_files"}',
    "search": '{"action":"search","pattern":"regex","glob":"*.py"}',
    "find": '{"action":"find","pattern":"*.test.js"}',
    "grep": '{"action":"grep","name":"x.py","pattern":"regex"}',
    "project_map": '{"action":"project_map"}',
    "web_search": '{"action":"web_search","query":"..."}',
    "fetch_url": '{"action":"fetch_url","url":"https://..."}',
    "git": '{"action":"git","args":["diff"]}  (read-only: status, diff, log, show)',
    "sh": '{"action":"sh","cmd":"npm test","secs":60}',
    "run_python": '{"action":"run_python","name":"x.py"}',
}


def run_sub(cfg, role, task, sandbox, steps=8, log=None):
    """Runs one helper to completion and returns its report (always a string, never raises for model or tool trouble)."""
    if role not in SUB_ROLES:
        return "error: unknown helper %r. Available: %s" % (role, ", ".join(sorted(SUB_ROLES)))
    job, allowed = SUB_ROLES[role]
    system = SUB_SYSTEM.format(role=role, job=job, steps=steps, tools="\n".join(TOOL_DOC[t] for t in allowed if t in TOOL_DOC))
    msgs = [{"role": "system", "content": system}, {"role": "user", "content": task}]
    last = ""
    for step in range(1, steps + 1):
        if _cancelled():
            return "(stopped)"
        try:
            reply, _r = chat(cfg, msgs, log or io.StringIO())
        except RuntimeError as e:
            return "error: the %s helper could not reach the model: %s" % (role, e)
        msgs.append({"role": "assistant", "content": reply})
        last = reply
        try:
            act = extract_json(reply)
        except ValueError:
            return reply.strip()  # plain prose counts as the report
        kind = act.get("action")
        if kind == "final":
            return str(act.get("answer", "")).strip() or "(the helper gave an empty report)"
        if kind not in allowed:
            result = "not allowed for the %s helper. Allowed: %s" % (role, ", ".join(allowed))
        elif kind == "git" and str((act.get("args") or [""])[0]) not in ("status", "diff", "log", "show"):
            result = "not allowed: the %s helper may only read git state (status, diff, log, show)" % role
        elif kind in ("sh", "run_python") and not sandbox.allow_shell and kind == "sh":
            result = "shell commands are not enabled for this run"
        else:
            try:
                result = str(sandbox.act(act))
            except Exception as e:
                result = "error: %s" % e
        if log is not None:
            log.write("~ [%s] %s\n" % (role, kind))
        msgs.append({"role": "user", "content": "Result:\n" + result[:5000]})
    return "(the %s helper ran out of steps)\n%s" % (role, last[:600])


def run_subs(cfg, jobs, sandbox, steps=8, log=None):
    """Runs several helpers at the same time (they mostly wait for the model) and returns one merged report."""
    jobs = [j for j in jobs if isinstance(j, dict)][:4]
    if not jobs:
        return "error: give at least one job like {\"role\":\"reviewer\",\"task\":\"...\"}"
    out = [None] * len(jobs)

    def work(i):
        j = jobs[i]
        out[i] = run_sub(cfg, str(j.get("role", "")), str(j.get("task", "")), sandbox, steps, log)

    try:
        import threading
        ts = [threading.Thread(target=work, args=(i,)) for i in range(len(jobs))]
        for t in ts:
            t.start()
        for t in ts:
            t.join()
    except (ImportError, RuntimeError):
        for i in range(len(jobs)):
            work(i)
    return "\n\n".join("## %s helper\n%s" % (jobs[i].get("role", "?"), out[i]) for i in range(len(jobs)))


def sub_action(cfg, act, sandbox, log=None):
    """The `agent` and `agents` actions of the main loop."""
    if act.get("action") == "agent":
        return run_sub(cfg, str(act.get("role", "")), str(act.get("task", "")), sandbox, int(act.get("steps") or 8), log)
    return run_subs(cfg, act.get("jobs") or [], sandbox, int(act.get("steps") or 8), log)
