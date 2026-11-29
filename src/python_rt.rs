//! Embedded RustPython runtime (feature `embedded-python`).
//!
//! The interpreter, its frozen stdlib and `ai_engine.py` live inside the binary, so the
//! Android user installs neither Python nor Rust. RustPython has no usable `ssl`/`subprocess`,
//! so the Rust host injects a native module `kryptx_native`:
//!   http_post(json) -> json   HTTPS via ureq
//!   kryptx(args)    -> str    the Rust analysis engines
//!   emit(text)      -> str    live output channel to the chat UI

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Set by the Stop button; the engine checks it between steps (`kryptx_native.cancelled`).
pub static CANCEL: AtomicBool = AtomicBool::new(false);

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

pub type Sink = Arc<dyn Fn(String) + Send + Sync>;

#[cfg(feature = "embedded-python")]
mod imp {
    use super::Sink;
    use rustpython_vm::{self as vm, builtins::PyBaseExceptionRef, VirtualMachine};
    use std::sync::atomic::Ordering;
    use std::sync::Mutex;

    static SINK: Mutex<Option<Sink>> = Mutex::new(None);
    /// One interpreter run at a time (a cancelled run may still be finishing its last request).
    static RUN_LOCK: Mutex<()> = Mutex::new(());

    /// Perform the HTTP request described by JSON: {"url","method","headers":{},"body","stream"}.
    /// Runs the request on a helper thread so the Stop button can abandon it immediately.
    fn do_request(request_json: &str) -> Result<Vec<String>, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        let req = request_json.to_string();
        std::thread::spawn(move || {
            let _ = tx.send(do_request_blocking(&req));
        });
        loop {
            match rx.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(r) => return r,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if super::CANCEL.load(Ordering::SeqCst) {
                        return Err("cancelled".into());
                    }
                }
                Err(_) => return Err("request thread failed".into()),
            }
        }
    }

    fn do_request_blocking(request_json: &str) -> Result<Vec<String>, String> {
        use std::io::{BufRead, Read};
        let v: serde_json::Value = serde_json::from_str(request_json).map_err(|e| e.to_string())?;
        let url = v["url"].as_str().unwrap_or_default().to_string();
        let body = v["body"].as_str().unwrap_or_default().to_string();
        let stream = v["stream"].as_bool().unwrap_or(false);
        let method = v["method"].as_str().unwrap_or("POST").to_uppercase();
        let mut req = ureq::request(&method, &url).timeout(std::time::Duration::from_secs(120));
        if let Some(h) = v["headers"].as_object() {
            for (k, val) in h {
                req = req.set(k, val.as_str().unwrap_or_default());
            }
        }
        let result = if method == "GET" { req.call() } else { req.send_string(&body) };
        let resp = match result {
            Ok(r) => r,
            Err(ureq::Error::Status(code, r)) => {
                let t = r.into_string().unwrap_or_default();
                return Err(format!("HTTP {code}: {}", t.chars().take(500).collect::<String>()));
            }
            Err(e) => return Err(format!("network error: {e}")),
        };
        if stream {
            let rd = std::io::BufReader::new(resp.into_reader());
            Ok(rd.lines().map_while(Result::ok).collect())
        } else {
            let mut s = String::new();
            resp.into_reader().take(8 << 20).read_to_string(&mut s).map_err(|e| e.to_string())?;
            Ok(vec![s])
        }
    }

    #[vm::pymodule]
    mod kryptx_native {
        use super::*;

        /// http_post(request_json) -> json string: {"lines":[..]} or {"error":".."}
        #[pyfunction]
        fn http_post(request_json: String) -> String {
            match do_request(&request_json) {
                Ok(lines) => serde_json::json!({ "lines": lines }).to_string(),
                Err(e) => serde_json::json!({ "error": e }).to_string(),
            }
        }

        /// kryptx(args) -> str : run a Kryptx CLI subcommand in-process.
        #[pyfunction]
        fn kryptx(args: Vec<String>) -> String {
            crate::cli::exec_args(&args)
        }

        /// cancelled(_) -> "1" when the Stop button was pressed, else "".
        #[pyfunction]
        fn cancelled(_unused: String) -> String {
            if super::super::CANCEL.load(Ordering::SeqCst) { "1".into() } else { String::new() }
        }

        /// emit(text) -> "" : stream text to the chat UI.
        #[pyfunction]
        fn emit(text: String) -> String {
            if let Some(s) = SINK.lock().unwrap().as_ref() {
                s(text);
            }
            String::new()
        }
    }

    fn py_err(vm: &VirtualMachine, e: PyBaseExceptionRef) -> String {
        let mut s = String::new();
        let _ = vm.write_exception(&mut s, &e);
        s
    }

    const DRIVER: &str = r#"
import sys, kryptx_native
sys.argv = ["kryptx-ai"]
class _Out:
    def write(self, s):
        kryptx_native.emit(s)
        return len(s)
    def flush(self):
        pass
sys.stdout = _Out()
sys.stderr = _Out()
try:
    import ai_engine
    ai_engine.main(ARGS)
except SystemExit as e:
    if e.code not in (None, 0):
        print("! " + str(e.code))
except BaseException as e:
    print("! %s: %s" % (type(e).__name__, e))
    try:
        import traceback
        for l in traceback.format_exc().splitlines()[-6:]:
            print("!   " + l)
    except BaseException:
        pass
"#;

    pub fn run_engine(args: &[String], sink: Sink) -> Result<(), String> {
        let _guard = RUN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        super::CANCEL.store(false, Ordering::SeqCst);
        *SINK.lock().unwrap() = Some(sink);
        let interp = vm::Interpreter::with_init(Default::default(), |vm| {
            vm.add_native_modules(rustpython_stdlib::get_module_inits());
            vm.add_frozen(rustpython_pylib::FROZEN_STDLIB);
            vm.add_native_module("kryptx_native".to_owned(), Box::new(kryptx_native::make_module));
            vm.add_frozen(vm::py_freeze!(dir = "ai"));
        });
        let r = interp.enter(|vm| {
            let scope = vm.new_scope_with_builtins();
            let list: Vec<_> = args.iter().map(|a| vm.ctx.new_str(a.as_str()).into()).collect();
            scope.globals.set_item("ARGS", vm.ctx.new_list(list).into(), vm).map_err(|e| py_err(vm, e))?;
            vm.run_code_string(scope, DRIVER, "<kryptx-ai>".to_owned()).map(|_| ()).map_err(|e| py_err(vm, e))
        });
        *SINK.lock().unwrap() = None;
        r
    }
}

#[cfg(feature = "embedded-python")]
pub use imp::run_engine;

#[cfg(not(feature = "embedded-python"))]
pub fn run_engine(_args: &[String], _sink: Sink) -> Result<(), String> {
    Err("built without the `embedded-python` feature".into())
}
