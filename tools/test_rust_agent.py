#!/usr/bin/env python3
"""End-to-end test of the Rust engine: `codeo agent` against a scripted fake model server,
with the real Python tool server and a real Python helper agent. Needs CODEO_BIN."""
import http.server, json, os, subprocess, sys, tempfile, threading

BIN = os.environ.get("CODEO_BIN")
if not BIN:
    print("CODEO_BIN not set - skipped")
    sys.exit(0)
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
replies = [
    '{"action":"write_file","name":"hello.py","content":"print(1+1)\\n"}',
    '{"action":"sh","cmd":"python3 hello.py"}',
    '{"action":"agent","role":"reviewer","task":"review hello.py"}',
    '{"action":"final","answer":"reviewed"}',   # the helper's own call
    '{"action":"read_file","name":"hello.py"}',
    '{"action":"final","answer":"hello.py prints 2"}',
]
lock = threading.Lock()


class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        self.rfile.read(int(self.headers["Content-Length"]))
        with lock:
            r = replies.pop(0) if replies else '{"action":"final","answer":"out of script"}'
        out = json.dumps({"choices": [{"message": {"content": r}}]}).encode()
        self.send_response(200); self.send_header("Content-Length", str(len(out))); self.end_headers(); self.wfile.write(out)

    def log_message(self, *a):
        pass


srv = http.server.HTTPServer(("127.0.0.1", 0), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
tmp = tempfile.mkdtemp()
env = dict(os.environ, CODEO_ENGINE_PY=os.path.join(ROOT, "ai", "ai_engine.py"))
base = [BIN, "agent", "-p", "custom", "-e", "http://127.0.0.1:%d/v1/chat/completions" % srv.server_port, "-m", "m", "-k", "k"]
p = subprocess.run(base + ["--agent", "--role", "code", "--sandbox", tmp + "/sb", "--confine", "--max-steps", "8", "make hello"], capture_output=True, text=True, env=env, timeout=90)
out = p.stdout
ok = all(x in out for x in ("● write_file(hello.py)", "Δ hello.py (+1 -0) new", "  └ wrote hello.py", "2", "## reviewer helper", "hello.py prints 2"))
assert ok and os.path.exists(tmp + "/sb/hello.py"), out + p.stderr
print("rust agent: all passed")
