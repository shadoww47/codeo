"""Codeo engine: sandbox."""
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
from codeo_engine.core import core_call
from codeo_engine.gitops import open_pr, run_git
from codeo_engine.prompts import CODEO_SUBCMDS
from codeo_engine.web import _http, _strip, web_search


def _exec_hint(res):
    """Tell the model what exit 126 / 127 mean on a phone, so it stops repeating the command."""
    r = str(res)
    if r.startswith("exit 126"):
        return r + "\n[hint: this program cannot run from here. The project folder is on shared storage, which Android mounts as non-executable, so chmod does not help; or the file is for another CPU. Do not retry the same command. Options: run it through its interpreter (python3 x.py, lua x.lua); for a native ARM64 program use {\"action\":\"run_binary\",\"name\":\"path\",\"args\":[]}; in YOLO mode {\"action\":\"install_tool\",\"name\":\"path\",\"as\":\"tool\"} copies it into the Termux home; otherwise give the final answer and tell the user what to run in Termux.]"
    if r.startswith("exit 127"):
        return r + "\n[hint: command not found. Check the spelling and the folder, or install the tool first; do not retry the same command.]"
    return res


def _elf_problem(path):
    """Return an error text when the file is a program for a different CPU than this phone, else ''."""
    try:
        with open(path, "rb") as f:
            h = f.read(20)
    except OSError:
        return ""
    if h[:4] != b"\x7fELF" or len(h) < 20:
        return ""
    names = {183: "aarch64", 62: "x86_64", 40: "arm", 3: "x86"}
    want = {"aarch64": 183, "arm64": 183, "armv8l": 40, "armv7l": 40, "x86_64": 62, "i686": 3}.get(platform.machine().lower())
    have = int.from_bytes(h[18:20], "little")
    if want and have != want and not (want == 183 and have == 40):
        return "error: this program is built for %s but the phone is %s, so it can never run here. Get an ARM64 build or build it from source; do not retry." % (names.get(have, "machine %d" % have), platform.machine())
    return ""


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
        return self.export_dir or os.path.join(os.getcwd(), "codeo_out")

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
        r = codeo_native.fetch_file(json.dumps({"url": whl["url"], "path": tmp, "limit": 30000000}))
        if not r.startswith("ok"):
            return ["%s: %s" % (pkg, r)]
        u = codeo_native.unzip(json.dumps({"zip": tmp, "dest": pk}))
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
        exe = os.environ.get("CODEO_BIN", "codeo")
        if os.path.isabs(exe) and not os.path.exists(exe):
            return "the codeo helper tool is not installed in Termux (the user can run the Codeo setup command again: Settings > Termux). Do the analysis with run_python scripts meanwhile."
        return self._run([exe] + args)

    _SKIP_DIRS = (".git", "node_modules", "pkgs", "__pycache__", "target", "build", ".gradle", "venv", ".venv", "dist")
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
            fast = core_call("diff", {"old": old, "new": new, "name": name, "context": 2})
            if fast and fast.get("ok") and isinstance(fast.get("out"), str):
                d = fast["out"].splitlines()[2:]
            else:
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
            fast = core_call("read_file", {"path": self.path(a["name"]), "name": a["name"], "start": int(a.get("start") or 0), "end": int(a.get("end") or 0)})
            if fast and fast.get("ok"):
                return fast["out"]
            with open(self.path(a["name"]), "rb") as f:
                raw = f.read(2000000)
            text = raw.decode("utf-8", "replace")
            if a.get("start") or a.get("end"):
                lines = text.splitlines()
                lo = max(1, int(a.get("start") or 1))
                hi = min(len(lines), int(a.get("end") or lo + 199))
                body = "\n".join("%d: %s" % (i, lines[i - 1]) for i in range(lo, hi + 1))
                return (body[:12000] or "(no such lines)") + "\n(lines %d-%d of %d)" % (lo, hi, len(lines))
            if len(text) > 12000:
                return text[:12000] + "\n... (%d more chars; read a range with start and end line numbers)" % (len(text) - 12000)
            return text
        if k == "edit_file":
            target = self.path(a["name"])
            with open(target, "r", encoding="utf-8") as f0:
                old_text = f0.read()
            find, repl = str(a.get("old", "")), str(a.get("new", ""))
            fast = core_call("edit_text", {"text": old_text, "old": find, "new": repl, "all": bool(a.get("all")), "name": a["name"]})
            if fast and fast.get("ok") and isinstance(fast.get("text"), str):
                self._backup(a["name"], target, old_text)
                with open(target, "w", encoding="utf-8") as f:
                    f.write(fast["text"])
                self._diff(a["name"], old_text, fast["text"])
                n = int(fast.get("count", 1))
                return "edited %s (%d replacement%s)" % (a["name"], n, "s" if n != 1 else "")
            if fast and fast.get("ok") is False and str(fast.get("error", "")).startswith("error:"):
                return fast["error"]
            if not find:
                return "error: edit_file needs a non-empty old text (copy it exactly from the file)"
            n = old_text.count(find)
            if n == 0:
                return "error: old text not found in %s. Read the file again and copy the text exactly, including spaces and indentation." % a["name"]
            if n > 1 and not a.get("all"):
                return "error: old text appears %d times in %s. Add more surrounding lines to make it unique, or set \"all\":true." % (n, a["name"])
            new_text = old_text.replace(find, repl) if a.get("all") else old_text.replace(find, repl, 1)
            self._backup(a["name"], target, old_text)
            with open(target, "w", encoding="utf-8") as f:
                f.write(new_text)
            self._diff(a["name"], old_text, new_text)
            return "edited %s (%d replacement%s)" % (a["name"], n if a.get("all") else 1, "s" if a.get("all") and n != 1 else "")
        if k == "find":
            import fnmatch
            pat = str(a.get("pattern", "*"))
            fast = core_call("find", {"root": self.root, "pattern": pat})
            if fast and fast.get("ok"):
                return fast["out"]
            hits = []
            for dp, dn, fn in os.walk(self.root):
                dn[:] = [d for d in dn if d not in self._SKIP_DIRS]
                for f in fn:
                    rel = os.path.relpath(os.path.join(dp, f), self.root).replace(os.sep, "/")
                    if fnmatch.fnmatch(f, pat) or fnmatch.fnmatch(rel, pat):
                        hits.append(rel)
                if len(hits) > 300:
                    break
            hits.sort()
            return "\n".join(hits[:200]) + ("\n... %d more" % (len(hits) - 200) if len(hits) > 200 else "") if hits else "no files match"
        if k == "search":
            if str(a.get("path", ".")) in (".", ""):
                fast = core_call("search", {"root": self.root, "pattern": str(a.get("pattern", "")), "glob": "" if str(a.get("glob", "*")) == "*" else str(a.get("glob")), "ignore_case": True, "max": 80})
                if fast and fast.get("ok"):
                    return fast["out"]
            try:
                pat = re.compile(str(a.get("pattern", "")), re.I)
            except re.error as e:
                return "error: bad regex: %s" % e
            import fnmatch
            gl = str(a.get("glob", "*"))
            base = self.path(str(a.get("path", ".")))
            out, scanned = [], 0
            for dp, dn, fn in os.walk(base):
                dn[:] = [d for d in dn if d not in self._SKIP_DIRS]
                for f in sorted(fn):
                    if not fnmatch.fnmatch(f, gl):
                        continue
                    fp = os.path.join(dp, f)
                    try:
                        if os.path.getsize(fp) > 1500000:
                            continue
                        with open(fp, "rb") as fh:
                            data = fh.read()
                    except OSError:
                        continue
                    if b"\x00" in data[:2000]:
                        continue
                    scanned += 1
                    for i, ln in enumerate(data.decode("utf-8", "replace").splitlines(), 1):
                        if pat.search(ln):
                            out.append("%s:%d: %s" % (os.path.relpath(fp, self.root).replace(os.sep, "/"), i, ln.strip()[:180]))
                            if len(out) >= 80:
                                return "\n".join(out) + "\n... (stopped at 80 matches)"
            return "\n".join(out) if out else "no matches in %d files" % scanned
        if k == "project_map":
            fast = core_call("project_map", {"root": self.root})
            if fast and fast.get("ok"):
                return fast["out"]
            counts, lines = {}, []
            for dp, dn, fn in os.walk(self.root):
                dn[:] = sorted(d for d in dn if d not in self._SKIP_DIRS)
                depth = os.path.relpath(dp, self.root).count(os.sep) + (0 if dp == self.root else 1)
                for f in sorted(fn):
                    ext_ = os.path.splitext(f)[1].lower() or f
                    counts[ext_] = counts.get(ext_, 0) + 1
                    if depth <= 2 and len(lines) < 120:
                        try:
                            sz = os.path.getsize(os.path.join(dp, f))
                        except OSError:
                            sz = 0
                        lines.append("%s%s (%d B)" % ("  " * depth, os.path.relpath(os.path.join(dp, f), self.root).replace(os.sep, "/"), sz))
            top = ", ".join("%s x%d" % kv for kv in sorted(counts.items(), key=lambda kv: -kv[1])[:10])
            marks = [m for m in ("package.json", "Cargo.toml", "pyproject.toml", "requirements.txt", "go.mod", "pom.xml", "build.gradle", "build.gradle.kts", "Makefile", "CMakeLists.txt", "CODEO.md", "README.md") if os.path.exists(os.path.join(self.root, m))]
            return "files by type: %s\nproject markers: %s\n%s" % (top or "(empty)", ", ".join(marks) or "none", "\n".join(lines))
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
        if k in ("git", "pr"):
            cwd = self.path(str(a.get("dir", "."))) if a.get("dir") else self.root
            tok = os.environ.get("CODEO_GIT_TOKEN", "")
            if k == "pr":
                return open_pr(cwd, a, tok)
            return run_git(cwd, a.get("args") or [], tok)
        if k == "sh":
            if not self.allow_shell:
                return "denied: shell commands need YOLO mode (turn it on with /yolo)"
            cmd = str(a.get("cmd", "")).strip()
            if not cmd:
                return "error: empty cmd"
            secs = max(1, min(int(a.get("secs", 30)), 300))
            fast = core_call("check_command", {"cmd": cmd})
            if fast and fast.get("ok") and fast.get("blocked"):
                return fast["out"]
            low = " %s " % re.sub(r"[\n;&|]", " ", cmd.lower())
            for bad in (" rm -rf /", " rm -fr /", " mkfs", " dd if=", " reboot ", " su ", " pm uninstall", " pm clear", "/data/data", " chmod -r 777 /", " chown -r ", ":(){", " > /dev/sd", " mv / ", " git push --force", " git push -f", " git reset --hard origin", " format "):
                if bad in low:
                    return "denied: blocked command pattern %r" % bad.strip()
            if self.confine:
                why = self._outside(cmd)
                if why:
                    return why
            if codeo_native is not None and hasattr(codeo_native, "sh"):
                return codeo_native.sh(json.dumps({"cmd": cmd, "cwd": self.root, "secs": secs}))[:8000]
            if subprocess is None:
                return "error: no shell available in this build"
            old = self.timeout
            self.timeout = secs
            try:
                return _exec_hint(self._run(["sh", "-c", cmd]))
            finally:
                self.timeout = old
        if k == "run_binary":
            if not self.allow_shell:
                return "denied: running programs needs YOLO mode (turn it on with /yolo)"
            p = self.path(str(a.get("name", "")))
            if not os.path.isfile(p):
                return "error: %s is not a file in the project" % a.get("name")
            bad = _elf_problem(p)
            if bad:
                return bad
            loader = next((l for l in ("/system/bin/linker64", "/system/bin/linker") if os.path.exists(l)), "")
            if not loader:
                return "error: no system loader found; this only works on Android"
            args = " ".join(shlex.quote(str(x)) for x in (a.get("args") or []))
            return self._act({"action": "sh", "cmd": "%s %s %s" % (loader, shlex.quote(p), args), "secs": a.get("secs", 30)})
        if k == "install_tool":
            if not self.allow_shell or self.confine:
                return "denied: copying a program into the Termux home needs YOLO mode"
            p = self.path(str(a.get("name", "")))
            if not os.path.isfile(p):
                return "error: %s is not a file in the project" % a.get("name")
            bad = _elf_problem(p)
            if bad and not open(p, "rb").read(2) == b"#!":
                return bad
            as_ = re.sub(r"[^A-Za-z0-9._-]", "", str(a.get("as") or os.path.basename(p)))[:40]
            if not as_:
                return "error: give a simple name in 'as'"
            dest_dir = os.path.join(os.path.expanduser("~"), ".codeo", "bin")
            os.makedirs(dest_dir, exist_ok=True)
            dest = os.path.join(dest_dir, as_)
            shutil.copyfile(p, dest)
            os.chmod(dest, 0o755)
            return "installed %s. Run it with: sh ~/.codeo/bin/%s <args>" % (as_, as_)
        if k == "unzip":
            if codeo_native is None:
                return self._run(["unzip", "-o", self.path(a["name"]), "-d", self.path(str(a.get("dest", "out")))])
            return codeo_native.unzip(json.dumps({"zip": self.path(a["name"]), "dest": self.path(str(a.get("dest", "out")))}))
        if k == "export":
            names = a.get("names") or [a.get("name")]
            res = self.export([str(n) for n in names if n])
            return "exported to %s:\n%s" % (self._export_target(), "\n".join(res)) if res else "nothing to export"
        if k == "download" and codeo_native is not None and hasattr(codeo_native, "fetch_file"):
            name = str(a.get("name") or os.path.basename(urllib.parse.urlparse(str(a.get("url", ""))).path) or "download.bin")
            r = codeo_native.fetch_file(json.dumps({"url": str(a.get("url", "")), "path": self.path(name), "limit": 50000000}))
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
                return codeo_native.codeo(args)[:4000]
            return self._kx(args)
        if k == "run_python":
            if subprocess is None:
                return self._inproc(a["name"])
            return self._run([sys.executable or "python3", self.path(a["name"])])
        if k == "codeo":
            args = [str(x) for x in a.get("args", [])]
            if not args or args[0] not in CODEO_SUBCMDS:
                return "denied: subcommand must be one of %s" % sorted(CODEO_SUBCMDS)
            for x in args[1:]:  # keep file args inside the sandbox
                if not x.startswith("-") and os.path.sep in x:
                    self.path(x)
            args = ["--out", self.root] + args
            if subprocess is None:  # embedded: call the Rust engines directly
                os.chdir(self.root)
                return codeo_native.codeo(args)[:4000]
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
                if codeo_native is None or not hasattr(codeo_native, "fetch_file"):
                    return "install unavailable in this build"
                return "\n".join(self._pypi_install(pkg))[:3000] + "\n(import it from a run_python script; native packages are not supported)"
            return self._run([sys.executable or "python3", "-m", "pip", "install", "--target", os.path.join(self.root, "pkgs"), pkg])
        return "unknown action %r" % k
