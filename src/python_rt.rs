//! Embedded RustPython runtime (feature `embedded-python`).
//!
//! The interpreter, its frozen stdlib and `ai_engine.py` all live inside the
//! binary, so the Android user installs neither Python nor Rust.
//! RustPython has no usable `ssl`/`subprocess`, so the Rust host injects a native
//! module `kryptx_native` (HTTPS via ureq, plus the Rust Lua engines); ai_engine.py
//! detects it automatically.

#[cfg(feature = "embedded-python")]
mod imp {
    use rustpython_vm::{self as vm, builtins::PyBaseExceptionRef, PyResult, VirtualMachine};

    #[vm::pymodule]
    mod kryptx_native {
        use super::*;
        use std::io::{BufRead, Read};

        /// http_post(request_json, stream) -> list[str]  (lines if stream, else [body])
        /// request_json = {"url": .., "headers": {..}, "body": ".."}
        #[pyfunction]
        fn http_post(request_json: String, stream: bool, vm: &VirtualMachine) -> PyResult<Vec<String>> {
            let v: serde_json::Value = serde_json::from_str(&request_json).map_err(|e| vm.new_value_error(e.to_string()))?;
            let url = v["url"].as_str().unwrap_or_default().to_string();
            let body = v["body"].as_str().unwrap_or_default().to_string();
            let mut req = ureq::post(&url).timeout(std::time::Duration::from_secs(120));
            if let Some(h) = v["headers"].as_object() {
                for (k, val) in h {
                    req = req.set(k, val.as_str().unwrap_or_default());
                }
            }
            let resp = match req.send_string(&body) {
                Ok(r) => r,
                Err(ureq::Error::Status(code, r)) => {
                    let t = r.into_string().unwrap_or_default();
                    return Err(vm.new_runtime_error(format!("HTTP {code}: {}", t.chars().take(500).collect::<String>())));
                }
                Err(e) => return Err(vm.new_runtime_error(format!("network error: {e}"))),
            };
            if stream {
                let rd = std::io::BufReader::new(resp.into_reader());
                Ok(rd.lines().map_while(Result::ok).collect())
            } else {
                let mut s = String::new();
                resp.into_reader().take(8 << 20).read_to_string(&mut s).map_err(|e| vm.new_runtime_error(e.to_string()))?;
                Ok(vec![s])
            }
        }

        /// kryptx(args) -> str : run a Kryptx CLI subcommand in-process.
        #[pyfunction]
        fn kryptx(args: Vec<String>) -> String {
            crate::cli::exec_args(&args)
        }
    }

    fn py_err(vm: &VirtualMachine, e: PyBaseExceptionRef) -> String {
        let mut s = String::new();
        let _ = vm.write_exception(&mut s, &e);
        s
    }

    pub fn run_engine(args: &[String]) -> Result<String, String> {
        let interp = vm::Interpreter::with_init(Default::default(), |vm| {
            vm.add_native_modules(rustpython_stdlib::get_module_inits());
            vm.add_frozen(rustpython_pylib::FROZEN_STDLIB);
            vm.add_native_module("kryptx_native".to_owned(), Box::new(kryptx_native::make_module));
            vm.add_frozen(vm::py_freeze!(dir = "ai"));
        });
        interp.enter(|vm| {
            let driver = "import io, sys, ai_engine\nbuf = io.StringIO()\nold = sys.stdout\nsys.stdout = buf\ntry:\n    ai_engine.main(ARGS)\nexcept SystemExit as e:\n    buf.write(str(e.code) + '\\n' if e.code not in (None, 0) else '')\nexcept BaseException as e:\n    buf.write('error: %s\\n' % e)\nfinally:\n    sys.stdout = old\nOUT = buf.getvalue()\n";
            let scope = vm.new_scope_with_builtins();
            let list: Vec<_> = args.iter().map(|a| vm.ctx.new_str(a.as_str()).into()).collect();
            scope.globals.set_item("ARGS", vm.ctx.new_list(list).into(), vm).map_err(|e| py_err(vm, e))?;
            vm.run_code_string(scope.clone(), driver, "<kryptx-ai>".to_owned()).map_err(|e| py_err(vm, e))?;
            let out = scope.globals.get_item("OUT", vm).map_err(|e| py_err(vm, e))?;
            out.str(vm).map(|s| s.to_string()).map_err(|e| py_err(vm, e))
        })
    }
}

#[cfg(feature = "embedded-python")]
pub use imp::run_engine;

#[cfg(not(feature = "embedded-python"))]
pub fn run_engine(_args: &[String]) -> Result<String, String> {
    Err("built without the `embedded-python` feature".into())
}
