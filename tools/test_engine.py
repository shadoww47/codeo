#!/usr/bin/env python3
"""Engine checks used by CI and by hand.

  python3 tools/test_engine.py                   Python paths only
  CODEO_BIN=target/release/codeo python3 tools/test_engine.py   also compares the Rust core with the Python paths
"""
import os
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "ai"))
import ai_engine as E  # noqa: E402

fails = []


def check(name, cond, extra=""):
    print(("ok   " if cond else "FAIL ") + name + ((" - " + extra) if (extra and not cond) else ""))
    if not cond:
        fails.append(name)


def project():
    d = tempfile.mkdtemp(prefix="codeo_t_")
    with open(os.path.join(d, "a.py"), "w") as f:
        f.write("def hello():\n    return 1\n\nclass Foo:\n    pass\n")
    os.makedirs(os.path.join(d, "sub"))
    with open(os.path.join(d, "sub", "r.md"), "w") as f:
        f.write("# readme\nhello world\n")
    return d


def run(d, core):
    if core:
        os.environ.pop("CODEO_NO_CORE", None)
    else:
        os.environ["CODEO_NO_CORE"] = "1"
    E._CORE_STATE.update(ok=None, exe=None)
    sb = E.Sandbox(d, allow_shell=True)
    out = {
        "search": sb.act({"action": "search", "pattern": "def \\w+"}),
        "find": sb.act({"action": "find", "pattern": "*.md"}),
        "read": sb.act({"action": "read_file", "name": "a.py", "start": 1, "end": 2}),
        "edit": sb.act({"action": "edit_file", "name": "a.py", "old": "return 1", "new": "return 2"}),
        "edit_dup": sb.act({"action": "edit_file", "name": "a.py", "old": "a", "new": "b"}),
        "edit_none": sb.act({"action": "edit_file", "name": "a.py", "old": "zzz", "new": "b"}),
        "blocked": sb.act({"action": "sh", "cmd": "git push --force origin main"}),
        "diff": sb.last_diff,
    }
    sb.act({"action": "edit_file", "name": "a.py", "old": "return 2", "new": "return 1"})
    out["map_has_py"] = "a.py" in sb.act({"action": "project_map"}) or "Python" in sb.act({"action": "project_map"})
    return out


d = project()
py = run(d, False)
check("python search", py["search"].startswith("a.py:1:"), py["search"])
check("python edit", py["edit"].startswith("edited a.py"), py["edit"])
check("python edit duplicate refused", "appears" in py["edit_dup"], py["edit_dup"])
check("python edit missing refused", "not found" in py["edit_none"], py["edit_none"])
check("python blocks force push", py["blocked"].startswith("denied"), py["blocked"])
check("python project_map", py["map_has_py"])

exe = os.environ.get("CODEO_BIN", "")
if exe and os.path.exists(exe):
    rs = run(d, True)
    check("rust core answered", E._CORE_STATE["ok"] is True)
    for k in ("search", "find", "read", "edit", "edit_dup", "edit_none", "blocked", "diff"):
        check("rust == python: " + k, rs[k] == py[k], "%r vs %r" % (rs[k], py[k]))
    check("rust project_map", rs["map_has_py"])
    os.environ["CODEO_BIN"] = "/nonexistent/codeo"
    E._CORE_STATE.update(ok=None, exe=None)
    os.environ.pop("CODEO_NO_CORE", None)
    check("missing helper falls back to python", E.Sandbox(d).act({"action": "find", "pattern": "*.md"}).strip() == "sub/r.md")
    os.environ["CODEO_BIN"] = exe
else:
    print("skip  Rust comparison (set CODEO_BIN)")

# git: local init, commit, push to a local bare repo, force push refused, reset not allowed
os.environ["CODEO_NO_CORE"] = "1"
g = tempfile.mkdtemp(prefix="codeo_g_")
subprocess.run(["git", "init", "-q", "--bare", os.path.join(g, "remote.git")], check=True)
w = os.path.join(g, "w")
os.makedirs(w)
sb = E.Sandbox(w)
git = lambda *a: sb.act({"action": "git", "args": list(a)})
git("init", "-b", "main")
open(os.path.join(w, "x.txt"), "w").write("hi\n")
git("add", "x.txt")
check("git commit", "1 file changed" in git("commit", "-m", "first"))
git("remote", "add", "origin", os.path.join(g, "remote.git"))
check("git push", "main" in git("push", "origin", "main"))
check("git force push refused", git("push", "--force", "origin", "main").startswith("denied"))
check("git reset refused", "not allowed" in git("reset", "--hard"))
check("git token redacted", "SECRET123" not in E.redact("https://x:SECRET123@github.com/a/b SECRET123", "SECRET123"))
check("pr needs token", sb.act({"action": "pr", "title": "t"}).startswith("error: no GitHub token"))
check("readonly git needs no prompt", E.git_is_readonly({"args": ["status"]}) and not E.git_is_readonly({"args": ["push"]}))

# context trimming
msgs = [{"role": "system", "content": "s"}, {"role": "user", "content": "task"}]
for i in range(12):
    msgs += [{"role": "assistant", "content": "a" * 900}, {"role": "user", "content": "Result: " + "r" * 3000}]
t = E.trim_context(msgs, 30000)
check("trim keeps length and ends", len(t) == len(msgs) and t[-1] == msgs[-1] and t[0] == msgs[0])
check("trim shrinks old results", sum(len(m["content"]) for m in t) < 30000)

# sub-agents with a scripted model
import json as _json
script = {"researcher": [], "reviewer": []}
def fake_chat(cfg, msgs, log):
    role = msgs[0]["content"].split("(")[1].split(")")[0]
    n = sum(1 for m in msgs if m["role"] == "assistant")
    if role == "reviewer" and n == 0:
        return _json.dumps({"action": "write_file", "name": "x", "content": "no"}), ""   # not allowed for a reviewer
    if n == 0 or (role == "reviewer" and n == 1):
        return _json.dumps({"action": "read_file", "name": "a.py"}), ""
    return _json.dumps({"action": "final", "answer": "%s found: def hello" % role}), ""
real_chat = E.chat
E.chat = fake_chat
E.sub_action.__globals__["chat"] = fake_chat
d2 = project()
sb2 = E.Sandbox(d2, allow_shell=False)
r = E.sub_action(None, {"action": "agents", "jobs": [{"role": "researcher", "task": "t"}, {"role": "reviewer", "task": "t"}]}, sb2)
check("sub-agents run in parallel and merge", "## researcher helper" in r and "## reviewer helper" in r and "reviewer found" in r, r)
check("helper cannot write", not os.path.exists(os.path.join(d2, "x")))
check("unknown helper refused", E.sub_action(None, {"action": "agent", "role": "boss", "task": "t"}, sb2).startswith("error: unknown helper"))
check("tester asks permission, reviewer does not", E._runs_commands({"action": "agent", "role": "tester"}) and not E._runs_commands({"action": "agent", "role": "reviewer"}))
shutil.rmtree(d2, ignore_errors=True)

# exit 126 hint, wrong-CPU programs, install_tool rules, stop after 8 failures
import platform as _pl, stat as _st
d3 = project()
open(os.path.join(d3, "prog"), "w").write("#!/bin/sh\necho hi\n")
os.chmod(os.path.join(d3, "prog"), 0o644)
sb3 = E.Sandbox(d3, allow_shell=True)
r = sb3.act({"action": "sh", "cmd": "./prog"})
check("exit 126 gets a hint", r.startswith("exit 126") and "Do not retry" in r, r)
want = {"aarch64": 183, "arm64": 183, "x86_64": 62}.get(_pl.machine().lower())
if want:
    wrong = 62 if want != 62 else 183
    open(os.path.join(d3, "elf"), "wb").write(b"\x7fELF" + b"\x02\x01\x01" + b"\x00" * 11 + wrong.to_bytes(2, "little") + b"\x00" * 10)
    r = sb3.act({"action": "run_binary", "name": "elf"})
    check("wrong-CPU program refused", "can never run here" in r, r)
sb4 = E.Sandbox(d3, allow_shell=True, confine=True)
check("install_tool needs YOLO", sb4.act({"action": "install_tool", "name": "prog"}).startswith("denied"))
check("run_binary needs shell", E.Sandbox(d3, allow_shell=False).act({"action": "run_binary", "name": "prog"}).startswith("denied"))
check("sh step shows the command", E._brief({"action": "sh", "cmd": "ls\npwd"}) == "ls \u23ce pwd")
n = [0]
def failing_chat(cfg, msgs, log):
    n[0] += 1
    return _json.dumps({"action": "sh", "cmd": "exit 3; #%d" % n[0]}), ""
E.chat = failing_chat
E.run_agent.__globals__["chat"] = failing_chat
import io as _io
buf = _io.StringIO()
sb5 = E.Sandbox(d3, allow_shell=True)
ans = E.run_agent(E.Config(api_key="k"), "go", sb5, max_steps=20, log=buf)
check("run stops itself after 8 failures", n[0] == 8 and "stopped: 8 failures in a row" in (ans or ""), "%s %s" % (n[0], ans))
m = [0]
def same_chat(cfg, msgs, log):
    m[0] += 1
    return _json.dumps({"action": "list_files"}), ""
E.chat = same_chat
E.run_agent.__globals__["chat"] = same_chat
ans = E.run_agent(E.Config(api_key="k"), "go", E.Sandbox(d3, allow_shell=True), max_steps=20, log=_io.StringIO())
check("run stops when it repeats itself", m[0] == 4 and "kept repeating" in (ans or ""), "%s %s" % (m[0], ans))
check("shared storage is detected", E._shared_storage("/storage/emulated/0/Codeo") and not E._shared_storage("/data/data/com.termux/files/home/p"))
pv = E._preview(E.Sandbox(d3, allow_shell=True), {"action": "write_file", "name": "newfile.txt", "content": "a\nb"})
check("preview of a new file", pv == "+a\n+b", pv)
pv = E._preview(E.Sandbox(d3, allow_shell=True), {"action": "edit_file", "name": "prog", "old": "echo hi", "new": "echo bye"})
check("preview of an edit", pv == "-echo hi\n+echo bye", pv)
E.ASK_ONLY[:] = ["write_file"]
check("review mode skips shell questions", E._ask(os.path.join(d3, "askx"), {"action": "sh", "cmd": "ls"}) is True)
E.ASK_ONLY[:] = []
shutil.rmtree(d3, ignore_errors=True)
E.chat = fake_chat

for x in (d, g):
    shutil.rmtree(x, ignore_errors=True)
print("\n%d failed" % len(fails) if fails else "\nall passed")
sys.exit(1 if fails else 0)
