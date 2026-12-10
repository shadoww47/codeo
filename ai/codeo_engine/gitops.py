"""Codeo engine: git and GitHub pull requests."""
# --- stdlib header ---
import json
import os
import re
import sys
import stat
import tempfile
try:
    import subprocess
except ImportError:  # embedded RustPython has no subprocess
    subprocess = None
import urllib.error
import urllib.request
# --- end header ---

GIT_OK = ("clone", "init", "status", "diff", "log", "show", "add", "commit", "branch", "checkout", "switch", "pull", "push", "fetch",
          "remote", "stash", "merge", "restore", "tag", "rev-parse", "config", "mv", "rm")
GIT_READONLY = ("status", "diff", "log", "show", "rev-parse")
GIT_BAD_FLAGS = ("--force", "-f", "--force-with-lease", "--mirror", "--no-verify", "--delete", "-D", "--hard")
NO_TOKEN = "no GitHub token is set. Ask the user to add one in Codeo (Settings > Connectors > GitHub); it stays encrypted on the phone."


def git_is_readonly(a):
    args = a.get("args") or []
    return bool(args) and str(args[0]) in GIT_READONLY


def _askpass():
    """A tiny helper script that hands git the token from the environment, and only for github.com."""
    p = os.path.join(tempfile.gettempdir(), "codeo_askpass.sh")
    body = "#!/bin/sh\ncase \"$1\" in\n  *github.com*) case \"$1\" in Username*) echo x-access-token;; *) echo \"$CODEO_GIT_TOKEN\";; esac;;\n  *) exit 1;;\nesac\n"
    try:
        cur = open(p).read() if os.path.exists(p) else ""
        if cur != body:
            with open(p, "w") as f:
                f.write(body)
        os.chmod(p, stat.S_IRWXU)
    except OSError:
        pass
    return p


def redact(text, token):
    if token:
        text = text.replace(token, "***")
    return re.sub(r"(https://)[^/@\s]+@", r"\1***@", text)


def run_git(cwd, args, token="", timeout=120):
    if subprocess is None:
        return "error: git is not available in this environment"
    args = [str(x) for x in args]
    if not args or args[0] not in GIT_OK:
        return "error: git %s is not allowed here. Allowed: %s" % (args[0] if args else "", ", ".join(GIT_OK))
    for x in args[1:]:
        if x in GIT_BAD_FLAGS or (x.startswith("+") and ":" in x):
            return "denied: %s is blocked (no force pushes, hard resets or deleting branches). Ask the user to do it themselves." % x
    if args[0] == "config" and not (len(args) > 1 and args[1] in ("--get", "user.name", "user.email", "--list", "-l")):
        return "denied: git config is limited to reading and user.name / user.email"
    env = dict(os.environ)
    env["GIT_TERMINAL_PROMPT"] = "0"
    env["GIT_EDITOR"] = "true"
    if token:
        env["CODEO_GIT_TOKEN"] = token
        env["GIT_ASKPASS"] = _askpass()
    pre = ["git", "-c", "credential.helper="]
    if args[0] == "commit":
        pre += ["-c", "user.name=" + (os.environ.get("CODEO_GIT_NAME") or "Codeo"), "-c", "user.email=" + (os.environ.get("CODEO_GIT_EMAIL") or "codeo@users.noreply.github.com")]
    try:
        p = subprocess.run(pre + args, cwd=cwd, env=env, capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return "error: git %s timed out after %ds" % (args[0], timeout)
    except FileNotFoundError:
        return "error: git is not installed (in Termux: pkg install git)"
    out = (p.stdout.decode("utf-8", "replace") + p.stderr.decode("utf-8", "replace")).strip()
    out = redact(out, token)
    if p.returncode != 0:
        hint = ""
        if "Authentication failed" in out or "could not read Username" in out or "403" in out:
            hint = "\n(hint: the GitHub token is missing, expired, or lacks access to this repository. Contents read/write is needed to push.)" if token else "\n(hint: " + NO_TOKEN + ")"
        return ("error (exit %d): " % p.returncode) + out[:3000] + hint
    return (out[:6000] or "(done)")


def repo_slug(cwd, token=""):
    url = run_git(cwd, ["remote", "get-url", "origin"], token)
    m = re.search(r"github\.com[:/]+([^/\s]+)/([^/\s]+?)(?:\.git)?\s*$", url)
    return "%s/%s" % (m.group(1), m.group(2)) if m else ""


def open_pr(cwd, a, token):
    if not token:
        return "error: " + NO_TOKEN
    repo = str(a.get("repo") or "") or repo_slug(cwd, token)
    if not repo:
        return "error: could not tell which GitHub repository this is. Pass \"repo\":\"owner/name\"."
    head = str(a.get("head") or "") or run_git(cwd, ["rev-parse", "--abbrev-ref", "HEAD"], token).strip()
    base = str(a.get("base") or "main")
    title = str(a.get("title") or "").strip()
    if not title or head.startswith("error"):
        return "error: a pull request needs a title and a pushed branch (push first)"
    body = json.dumps({"title": title, "body": str(a.get("body") or ""), "head": head, "base": base, "draft": bool(a.get("draft"))}).encode("utf-8")
    req = urllib.request.Request("https://api.github.com/repos/%s/pulls" % repo, data=body, method="POST", headers={
        "Authorization": "Bearer " + token, "Accept": "application/vnd.github+json", "User-Agent": "codeo", "Content-Type": "application/json", "X-GitHub-Api-Version": "2022-11-28"})
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            d = json.loads(r.read().decode("utf-8", "replace"))
        return "opened pull request #%s: %s" % (d.get("number"), d.get("html_url"))
    except urllib.error.HTTPError as e:
        try:
            msg = json.loads(e.read().decode("utf-8", "replace"))
            detail = "; ".join(str(x.get("message") or x.get("code")) for x in msg.get("errors", [])) or msg.get("message", "")
        except Exception:
            detail = ""
        return redact("error: GitHub answered %d %s" % (e.code, detail), token)
    except Exception as e:
        return redact("error: %s" % e, token)
