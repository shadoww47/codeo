"""Codeo engine: talk."""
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
from codeo_engine.core import IMAGE_TYPES, ask_stream, file_context, image_parts
from codeo_engine.prompts import CHAT_SYSTEM


def run_talk(cfg, prompt, files, session):
    """Chat mode: one streamed reply, no tools. The conversation is kept in the session file."""
    hist = []
    if session:
        try:
            with open(session) as f:
                hist = json.load(f)
        except (OSError, ValueError):
            hist = []
    cfg.history = hist if isinstance(hist, list) else []
    full = prompt
    others = [f for f in (files or []) if os.path.splitext(f)[1].lower() not in IMAGE_TYPES]
    if others:
        full = file_context(others) + "\n\n" + prompt
    imgs = image_parts(files or [])
    if imgs:
        full = [{"type": "text", "text": full}] + imgs
    ask_stream(cfg, full, system=CHAT_SYSTEM, keep=True)
    if session:
        try:
            with open(session, "w") as f:
                json.dump(cfg.history[-60:], f)
        except OSError:
            pass
