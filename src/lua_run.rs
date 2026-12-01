//! Hooked Lua runner (real Lua 5.4 through `mlua`, feature `lua-runner`).
//!
//! The target script runs in a locked-down environment: no io / os / debug / package, a
//! time limit and a memory limit. `load`/`loadstring` are hooked so every layer a loader
//! unpacks is captured, and unknown globals (game, workspace, Instance, HttpGet ...) are
//! recording stubs, so a VM-protected script still reveals the URLs and APIs it calls.

#[derive(Default)]
pub struct RunResult {
    /// (label, bytes) of every chunk passed to load/loadstring/setclipboard/writefile
    pub dumps: Vec<(String, Vec<u8>)>,
    /// behaviour trace: prints, stub calls, errors
    pub log: Vec<String>,
    pub timed_out: bool,
    pub error: Option<String>,
}

#[cfg(feature = "lua-runner")]
const HARNESS: &str = r##"
local dump, log, dead = __dump, __log, __dead
__dump, __log, __dead = nil, nil, nil
local real_load = load
local real_pcall, real_xpcall = pcall, xpcall
local real_resume = coroutine.resume
local type, tostring, select, pairs, ipairs, setmetatable, getmetatable = type, tostring, select, pairs, ipairs, setmetatable, getmetatable
local fmt, concat = string.format, table.concat

local logged, nlog = {}, 0
local function note(s)
  if logged[s] or nlog >= 400 then return end
  logged[s] = true
  nlog = nlog + 1
  log(s)
end

local names = setmetatable({}, { __mode = "k" })
local function show(v)
  local t = type(v)
  if t == "string" then
    if #v > 120 then return fmt("%q", v:sub(1, 120)) .. "..(" .. #v .. " bytes)" end
    return fmt("%q", v)
  end
  return names[v] or tostring(v)
end

local cache, ncache = {}, 0
local mkstub
local zero = function() return 0 end
local function stub_meta(path)
  local mt = {
    __index = function(_, k) return mkstub(path .. "." .. tostring(k)) end,
    __newindex = function() end,
    __call = function(_, ...)
      local n, parts, first = select("#", ...), {}, (...)
      local skip = 0
      if first ~= nil and names[first] and path:sub(1, #names[first]) == names[first] then skip = 1 end
      for i = 1 + skip, n do parts[#parts + 1] = show((select(i, ...))) end
      note(path .. "(" .. concat(parts, ", ") .. ")")
      return mkstub(path .. "()")
    end,
    __tostring = function() return path end,
    __concat = function(a, b) return tostring(a) .. tostring(b) end,
    __len = zero, __unm = zero, __add = zero, __sub = zero, __mul = zero, __div = zero,
    __mod = zero, __pow = zero, __idiv = zero,
    __lt = function() return false end, __le = function() return false end,
  }
  return mt
end
mkstub = function(path)
  local c = cache[path]
  if c then return c end
  local s = {}
  names[s] = path
  if ncache < 5000 then cache[path] = s; ncache = ncache + 1 end
  return setmetatable(s, stub_meta(path))
end

-- ---------- sandbox environment (Lua 5.1 / Roblox flavoured) ----------
local env = {}
for _, k in ipairs({"assert","error","getmetatable","ipairs","next","pairs","rawequal","rawget","rawset","select","setmetatable","tonumber","tostring","type"}) do env[k] = _G[k] end
for _, lib in ipairs({"string", "table", "math", "utf8", "coroutine"}) do
  local c = {}
  for k, v in pairs(_G[lib]) do c[k] = v end
  env[lib] = c
end
env._VERSION = "Lua 5.1"
env._G = env
env.unpack = table.unpack
env.table.unpack = table.unpack
env.table.getn = function(t) return #t end
env.math.pow = function(a, b) return a ^ b end
env.math.atan2 = math.atan
env.math.mod = math.fmod
env.math.ldexp = function(m, e) return m * 2.0 ^ e end
env.string.gfind = string.gmatch
env.getfenv = function() return env end
env.setfenv = function(f) return f end
env.collectgarbage = function() return 0 end
env.os = { time = function() return 1700000000 end, clock = function() return 0.5 end, date = function() return "2024-01-01 00:00:00" end, getenv = function() return nil end }

-- pcall/xpcall/resume must not swallow the time-limit error
env.pcall = function(f, ...)
  local r = table.pack(real_pcall(f, ...))
  if dead() then error("kryptx: time limit", 0) end
  return table.unpack(r, 1, r.n)
end
env.xpcall = function(f, h, ...)
  local r = table.pack(real_xpcall(f, h, ...))
  if dead() then error("kryptx: time limit", 0) end
  return table.unpack(r, 1, r.n)
end
env.coroutine.resume = function(co, ...)
  local r = table.pack(real_resume(co, ...))
  if dead() then error("kryptx: time limit", 0) end
  return table.unpack(r, 1, r.n)
end

-- bit32 on top of 5.4 integers
local M = 0xFFFFFFFF
local function I(x) return math.floor(x) & M end
env.bit32 = {
  band = function(a, b, ...) local r = I(a) & I(b); for i = 1, select("#", ...) do r = r & I((select(i, ...))) end return r end,
  bor = function(a, b, ...) local r = I(a) | I(b); for i = 1, select("#", ...) do r = r | I((select(i, ...))) end return r end,
  bxor = function(a, b, ...) local r = I(a) ~ I(b); for i = 1, select("#", ...) do r = r ~ I((select(i, ...))) end return r end,
  bnot = function(a) return (~I(a)) & M end,
  lshift = function(a, n) n = math.floor(n); if n >= 32 or n <= -32 then return 0 end if n < 0 then return I(a) >> -n end return (I(a) << n) & M end,
  rshift = function(a, n) n = math.floor(n); if n >= 32 or n <= -32 then return 0 end if n < 0 then return (I(a) << -n) & M end return I(a) >> n end,
  arshift = function(a, n)
    a = I(a); n = math.floor(n)
    if a >= 0x80000000 then a = a - 0x100000000 end
    if n >= 32 then return a < 0 and M or 0 end
    return (a // (1 << n)) & M
  end,
  lrotate = function(a, n) a = I(a); n = math.floor(n) % 32; return ((a << n) | (a >> (32 - n))) & M end,
  rrotate = function(a, n) a = I(a); n = math.floor(n) % 32; return ((a >> n) | (a << (32 - n))) & M end,
  btest = function(a, b) return (I(a) & I(b)) ~= 0 end,
}
env.bit = env.bit32

-- ---------- hooks ----------
local n = 0
local function hooked_load(chunk, name, mode, e)
  if type(chunk) == "function" then
    local parts = {}
    while true do
      local p = chunk()
      if p == nil or p == "" then break end
      parts[#parts + 1] = p
    end
    chunk = concat(parts)
  end
  if names[chunk] then
    note("load of remote/dynamic value: " .. names[chunk])
    return function() return mkstub("loaded()") end
  end
  if type(chunk) ~= "string" then return nil, "bad chunk" end
  n = n + 1
  dump(tostring(n), chunk)
  note(fmt("load: captured layer %d (%d bytes)", n, #chunk))
  return real_load(chunk, name or "=?", "t", env)
end
env.load = hooked_load
env.loadstring = hooked_load
env.dofile = function() end
env.loadfile = function() return nil, "disabled" end
env.require = function(m) note("require(" .. show(m) .. ")") return mkstub("require()") end
local function printer(tag)
  return function(...)
    local parts = {}
    for i = 1, select("#", ...) do parts[#parts + 1] = show((select(i, ...))) end
    note(tag .. ": " .. concat(parts, " "))
  end
end
env.print = printer("print")
env.warn = printer("warn")
env.getgenv = function() return env end
env.getrenv = env.getgenv
env.getgc = function() return {} end
env.hookfunction = function(f) return f end
env.newcclosure = function(f) return f end
env.checkcaller = function() return true end
env.identifyexecutor = function() return "Kryptx", "1.0" end
env.setclipboard = function(s) dump("clipboard", tostring(s)) note("setclipboard(" .. show(s) .. ")") end
env.writefile = function(p, c) dump("file_" .. tostring(p), tostring(c)) note("writefile(" .. show(p) .. ")") end
env.readfile = function() return "" end
env.isfile = function() return false end
local function req(t)
  note("http request: " .. show(type(t) == "table" and (t.Url or t.url) or t))
  return { Success = true, StatusCode = 200, Body = "" }
end
env.request = req
env.http_request = req
setmetatable(env, { __index = function(_, k) return mkstub(tostring(k)) end })

return function(src)
  local f, err = real_load(src, "=target", "t", env)
  if not f then log("syntax error: " .. tostring(err)); return false end
  local ok, e = real_pcall(f)
  if not ok then log("script stopped: " .. tostring(e)) end
  return ok
end
"##;

#[cfg(feature = "lua-runner")]
pub fn run(src: &[u8], secs: u64) -> RunResult {
    use mlua::{HookTriggers, Lua, LuaOptions, StdLib, VmState};
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    let mut out = RunResult::default();
    let lua = match Lua::new_with(StdLib::STRING | StdLib::TABLE | StdLib::MATH | StdLib::UTF8 | StdLib::COROUTINE, LuaOptions::default()) {
        Ok(l) => l,
        Err(e) => {
            out.error = Some(format!("cannot start Lua: {e}"));
            return out;
        }
    };
    let _ = lua.set_memory_limit(96 << 20);
    let deadline = Instant::now() + Duration::from_secs(secs.clamp(1, 120));
    let dumps: Arc<Mutex<Vec<(String, Vec<u8>)>>> = Arc::new(Mutex::new(Vec::new()));
    let logs: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let setup = (|| -> mlua::Result<()> {
        let g = lua.globals();
        let d = dumps.clone();
        g.set(
            "__dump",
            lua.create_function(move |_, (name, text): (String, mlua::String)| {
                let mut v = d.lock().unwrap();
                let total: usize = v.iter().map(|x| x.1.len()).sum();
                if v.len() < 200 && total < (20 << 20) {
                    let bytes: Vec<u8> = text.as_bytes().to_vec();
                    v.push((name, bytes));
                }
                Ok(())
            })?,
        )?;
        let l = logs.clone();
        g.set(
            "__log",
            lua.create_function(move |_, msg: String| {
                l.lock().unwrap().push(msg);
                Ok(())
            })?,
        )?;
        g.set("__dead", lua.create_function(move |_, ()| Ok(Instant::now() > deadline || crate::python_rt::CANCEL.load(Ordering::SeqCst)))?)?;
        lua.set_hook(HookTriggers::new().every_nth_instruction(20_000), move |_lua, _dbg| {
            if Instant::now() > deadline || crate::python_rt::CANCEL.load(Ordering::SeqCst) {
                Err(mlua::Error::runtime("kryptx: time limit"))
            } else {
                Ok(VmState::Continue)
            }
        });
        Ok(())
    })();
    if let Err(e) = setup {
        out.error = Some(format!("setup failed: {e}"));
        return out;
    }
    let result: mlua::Result<bool> = (|| {
        let harness: mlua::Function = lua.load(HARNESS).eval()?;
        let s = lua.create_string(src)?;
        harness.call::<bool>(s)
    })();
    if let Err(e) = result {
        out.error = Some(format!("{e}"));
    }
    out.timed_out = Instant::now() > deadline;
    out.dumps = dumps.lock().unwrap().clone();
    out.log = logs.lock().unwrap().clone();
    out
}

#[cfg(not(feature = "lua-runner"))]
pub fn run(_src: &[u8], _secs: u64) -> RunResult {
    RunResult { error: Some("this build has no Lua runner (build with --features lua-runner)".into()), ..Default::default() }
}

/// Human-readable report for the CLI / chat.
pub fn report(r: &RunResult, secs: u64) -> String {
    let mut s = String::new();
    if let Some(e) = &r.error {
        s += &format!("! {e}\n");
    }
    s += &format!("hooked run: {} layer(s) captured", r.dumps.iter().filter(|d| d.0.chars().all(|c| c.is_ascii_digit())).count());
    if r.timed_out {
        s += &format!(" · stopped at the {secs}s limit (normal for scripts with loops)");
    }
    s += "\n";
    if r.dumps.is_empty() {
        s += "No loadstring layers captured: the script is probably a VM-protected loader that executes directly (IronBrew/Prometheus style). The trace below shows what it does.\n";
    }
    if !r.log.is_empty() {
        s += "\ntrace:\n";
        for l in r.log.iter().take(80) {
            s += &format!("  {}\n", l.chars().take(220).collect::<String>());
        }
        if r.log.len() > 80 {
            s += &format!("  … +{} more (full trace file written)\n", r.log.len() - 80);
        }
    }
    s
}
