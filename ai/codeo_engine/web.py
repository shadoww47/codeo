"""Codeo engine: web."""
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
from codeo_engine.core import _native


# --------------------------------------------------------------- web tools
def _http(url, method="GET", headers=None, body=None, timeout=30, limit=2000000):
    if not re.match(r"^https?://", url):
        raise ValueError("only http(s) URLs are allowed")
    h = {"User-Agent": "Mozilla/5.0 codeo-ai/1.0"}
    h.update(headers or {})
    if codeo_native:
        return "".join(_native({"url": url, "method": method, "headers": h, "body": body or ""}, False))[:limit]
    req = urllib.request.Request(url, data=body.encode() if body else None, headers=h, method=method)
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.read(limit).decode("utf-8", "replace")


def _strip(s):
    s = re.sub(r"(?is)<(script|style)[^>]*>.*?</\1>", " ", s)
    return re.sub(r"\s+", " ", _html.unescape(re.sub(r"<[^>]+>", " ", s))).strip()


def web_search(query, n=6):
    """DuckDuckGo HTML search (no API key). Override with CODEO_SEARCH_URL."""
    base = os.environ.get("CODEO_SEARCH_URL", "https://html.duckduckgo.com/html/")
    page = _http(base, "POST", {"Content-Type": "application/x-www-form-urlencoded"}, urllib.parse.urlencode({"q": query}))
    out = []
    for m in re.finditer(r'class="result__a"[^>]*href="([^"]+)"[^>]*>(.*?)</a>(.*?)(?=class="result__a"|\Z)', page, re.S):
        u = re.search(r"uddg=([^&\"]+)", m.group(1))
        url = urllib.parse.unquote(u.group(1)) if u else m.group(1)
        sn = re.search(r'class="result__snippet"[^>]*>(.*?)</a>', m.group(3), re.S)
        out.append("%d. %s\n   %s\n   %s" % (len(out) + 1, _strip(m.group(2)), url, _strip(sn.group(1)) if sn else ""))
        if len(out) >= n:
            break
    return "\n".join(out) or "no results"
