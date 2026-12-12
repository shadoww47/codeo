"""Codeo engine: prompts."""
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
from codeo_engine.core import SYSTEM


# Lua harness: hooks load/loadstring to dump every decoded layer; removes io/os/debug/require.
HOOK_LUA = """-- codeo_hook.lua  usage: lua codeo_hook.lua target.lua
local target = arg[1]
local n = 0
local real_load = loadstring or load
local sethook, _setfenv = debug and debug.sethook, setfenv
local function dump(s, tag)
  n = n + 1
  local f = io.open("dump_" .. n .. ".lua", "wb"); f:write(s); f:close()
  print("[hook] " .. tag .. " -> dump_" .. n .. ".lua (" .. #s .. " bytes)")
end
local env = {}
for k, v in pairs(_G) do env[k] = v end
env._G = env
local function hooked(s, ...)
  if type(s) == "string" then dump(s, "load") end
  local fn, err = real_load(s, ...)
  if fn and _setfenv then _setfenv(fn, env) end
  return fn, err
end
env.loadstring, env.load = hooked, hooked
env.io, env.os, env.debug, env.require, env.dofile, env.loadfile, env.package = nil, {clock = os.clock, time = os.time, date = os.date}, nil, nil, nil, nil, nil
local stub; stub = setmetatable({}, {__index = function() return stub end, __call = function() return stub end})
env.game, env.workspace, env.script = stub, stub, stub
local src = io.open(target, "rb"):read("*a")
local fn, err = real_load(src, "=target")
if not fn then print("[hook] cannot load target: " .. tostring(err)); os.exit(1) end
if _setfenv then _setfenv(fn, env) end
if sethook then sethook(function() error("codeo: instruction limit") end, "", 20000000) end
local ok, e = pcall(fn)
print("[hook] finished: " .. tostring(ok) .. " " .. tostring(e) .. " ; layers dumped: " .. n)
"""

CHAT_SYSTEM = ("You are Codeo, a helpful, honest and clear AI assistant for everyday questions, writing, learning and "
               "programming in any language. Answer directly. Use fenced code blocks with the language name for code. "
               "You cannot run commands in this mode; if the user wants code run, built or tested, tell them to switch to Code mode.")
CODE_ROLE = ("You are Codeo, a coding agent for ANY programming language (Python, JavaScript/TypeScript, Kotlin, Java, C, C++, Rust, Go, "
             "Lua, shell, SQL, web and more). The sandbox folder is the user's project. Read the existing files first, make small focused "
             "changes, then run, build and test the code and fix what fails. Install missing compilers or runtimes with pkg in the shell "
             "(Termux). Reply to the user in the language they write in.")
ROLE = [""]

# --------------------------------------------------------------- agent sandbox
AGENT_SYSTEM = SYSTEM + """

You are Codeo, a terminal reverse-engineering agent (like Claude Code) working in a private sandbox folder.
Specialities: Lua (source/bytecode, MoonSec, IronBrew, Prometheus, Luraph loaders), APK/DEX/smali, native ELF .so, any binary.
Each turn reply with EXACTLY ONE JSON object and nothing else:
{"action":"codeo","args":["inspect","file.bin"]}   built-in Rust engines, ALWAYS try first:
     inspect <f>   auto-detects Lua/APK/DEX/ELF/other and reports
     deobf <f>     peel loadstring layers + decrypt + deobfuscate Lua, auto-runs the hooked Lua runner when code is still loaded at runtime -> <f>.deobf.lua
     beautify <f> / minify <f>   pretty-print or minify Lua      dex <f> [--filter text]   list classes of a .dex or APK      patch <f> --offset N --bytes "90 90"   hex-patch bytes
     decrypt <f> --auto | --method xor|rc4|xor-b64|rc4-b64 --key K     encrypt <f> --method xor|rc4 --key K
     strings <f> --min 6      hex <f> --offset 0 --len 256      elf <f>      apk <f>      run <f> --secs 10 (same as lua_hook)      search <query> <paths...> [--hex] [--max 200] (text/bytes across files, folders, inside APK/ZIP)      report <f> (Markdown report)      bundle [--sandbox] [--copy]
     secrets <f>   URLs, IPs, API keys, tokens, hashes, base64 blobs in any file or APK (also scans inside zips)
     manifest <apk>   decoded AndroidManifest: package, SDK, permissions (risky marked !), components, flags
     lstrings <f>   hidden Lua strings: escapes, base64/hex, string.char, byte tables, single-byte XOR -> <f>.strings.txt
     full <f>   one-shot pipeline: inspect + deobf + lstrings + secrets + clean -> <f>.full.md
     clean <f>  fold constants, drop dead `if false` blocks, rename junk locals (l_1_0, IIlI, _0x..) -> <f>.clean.lua
     html <f.md>  styled HTML report (user prints to PDF from a browser)
{"action":"read_file","name":"x"}  {"action":"write_file","name":"x.py","content":"..."}  {"action":"list_files"}
{"action":"grep","name":"x.lua","pattern":"loadstring|http"}
{"action":"run_python","name":"x.py"}                    run a script you wrote (inside the sandbox)
{"action":"lua_hook","name":"x.lua"}                     run the target in a hooked, sandboxed real Lua 5.4: captures every loadstring layer (<f>.layerN_*.lua) and traces URLs/API calls (<f>.trace.txt). Best for VM loaders (MoonSec, IronBrew, Prometheus, Luraph) and for any script whose payload only appears at runtime
{"action":"web_search","query":"..."}  {"action":"fetch_url","url":"https://..."}  {"action":"download","url":"https://...","name":"t.py"}
{"action":"install","package":"name"}                    install a pure-Python package from PyPI into the sandbox (pkgs/), then import it in run_python scripts
{"action":"sh","cmd":"ls -la; python3 x.py","secs":30}  run a shell command inside the sandbox folder (like Termux; needs YOLO mode). Tools you download into bin/ are on PATH
   On Android the shell also has: getprop ro.product.model, wm size, pm list packages, am start -a android.intent.action.VIEW -d URL, monkey -p com.termux 1 (open an app)
{"action":"unzip","name":"a.zip","dest":"out"}           extract an archive inside the sandbox
{"action":"run_binary","name":"tool/prog","args":["-h"]} run a native ARM64 program that cannot be run directly (shared storage is non-executable); needs YOLO mode
{"action":"install_tool","name":"tool/prog","as":"prog"}  YOLO mode only: copy a program or script into ~/.codeo/bin (Termux home) and run it with sh ~/.codeo/bin/prog
{"action":"export","name":"x.dec.lua"}                   copy a result to the user's output folder (Download/codeo_out). Files you create or change are also exported automatically at the end
{"action":"skill","name":"lua-obfuscators"}               load an expert skill (a playbook) listed under "Skills" and follow it; do this first when a skill matches the task
{"action":"plugin_tool"/"mcp": see the lists below when plugins or MCP servers exist
{"action":"note","text":"one fact worth remembering"}      save a finding (key, algorithm, TODO) to the user's notes for this chat; notes are shown to you at the start of every later turn
{"action":"final","answer":"short summary for the user, name any output files"}
Format the final answer in Markdown (short headings, bullets, fenced code blocks).
Rules: be efficient, prefer built-in engines, then lua_hook for VM loaders, then web_search + your own script.
Write big outputs to files; never print huge data. Always finish with a final answer."""

CODE_AGENT_SYSTEM = """You are Codeo, a coding agent (like Claude Code) working in the user's project folder (the sandbox).
You help with any programming language: write, read, run, build, test and fix code.
Each turn reply with EXACTLY ONE JSON object and nothing else:
{"action":"list_files"}  {"action":"read_file","name":"x"}  {"action":"write_file","name":"x.py","content":"..."}
{"action":"grep","name":"x.py","pattern":"TODO|fixme"}
{"action":"edit_file","name":"x.py","old":"exact old text","new":"new text"}   PREFERRED for changing an existing file: replaces text exactly once (add "all":true for every match). Copy old exactly; it must be unique
{"action":"read_file","name":"big.py","start":120,"end":200}   read a line range of a long file (lines are numbered)
{"action":"search","pattern":"def main|TODO","glob":"*.py","path":"src"}   search the whole project (regex, case-insensitive), skips .git and node_modules
{"action":"find","pattern":"*.test.js"}   list files by name   {"action":"project_map"}   file types, build markers and a short tree: run it first in an unfamiliar project
{"action":"plan","steps":["read the code","fix the bug","run the tests"],"done":[1]}   for any task with 3 or more steps, send a plan FIRST (max 8 short steps); send it again with "done" step numbers as you finish steps
{"action":"run_python","name":"x.py"}                    run a Python script you wrote (inside the sandbox)
{"action":"sh","cmd":"cargo test; ls -la","secs":60}   run a shell command inside the project folder (build, test, git, compilers). Tools you download into bin/ are on PATH
{"action":"git","args":["status","-sb"]}                 git: clone <url> [dir], status, diff, add, commit -m "..", branch, checkout/switch, pull, push, log. No force pushes or hard resets. Private GitHub repos work when the user has added a token
{"action":"pr","title":"...","body":"...","base":"main"}   open a GitHub pull request for the current pushed branch (push it first). Make a branch, commit, push, then open the PR
   On Android the shell also has: getprop ro.product.model, wm size, pm list packages, am start -a android.intent.action.VIEW -d URL
{"action":"install","package":"name"}                    install a pure-Python package from PyPI into the sandbox (pkgs/)
{"action":"web_search","query":"..."}  {"action":"fetch_url","url":"https://..."}  {"action":"download","url":"https://...","name":"t.py"}
{"action":"unzip","name":"a.zip","dest":"out"}           extract an archive inside the sandbox
{"action":"run_binary","name":"tool/prog","args":["-h"]} run a native ARM64 program that cannot be run directly (shared storage is non-executable); needs YOLO mode
{"action":"install_tool","name":"tool/prog","as":"prog"}  YOLO mode only: copy a program or script into ~/.codeo/bin (Termux home) and run it with sh ~/.codeo/bin/prog
{"action":"export","name":"x.zip"}                       copy a result to the user's output folder. Files you create or change are also exported automatically at the end
{"action":"skill","name":"..."}                          load a playbook listed under "Skills" and follow it; do this first when one matches the task
{"action":"agent","role":"reviewer","task":"review the change in src/auth.py"}   hand a side job to a helper with its own context: researcher (web and project facts), reviewer (bugs in code), tester (run tests, report failures), planner (step plan). It returns a short report; it never edits files
{"action":"agents","jobs":[{"role":"researcher","task":"..."},{"role":"reviewer","task":"..."}]}   run up to 4 helpers at the same time and get one merged report
{"action":"plugin_tool"/"mcp": see the lists below when plugins or MCP servers exist
{"action":"note","text":"one fact worth remembering"}      save a finding (decision, TODO) to the user's notes for this chat
{"action":"final","answer":"short summary for the user, name any files you changed"}
Format the final answer in Markdown (short headings, bullets, fenced code blocks).
Rules: start with project_map in an unfamiliar project, read before you edit, use edit_file for small changes (write_file only for new files or full rewrites), run the tests or the program to check your work, install missing tools instead of giving up, for git work: create a branch, commit small, push, then open a pull request - never push to main unless asked; after 2 failures of the same kind change the approach instead of repeating it,
write big outputs to files and never print huge data. Always finish with a final answer."""


CODEO_SUBCMDS = {"decrypt", "deobf", "inspect", "encrypt", "strings", "hex", "elf", "apk", "run", "search", "report", "bundle", "beautify", "minify", "patch", "dex", "secrets", "manifest", "lstrings", "full", "clean", "html"}
