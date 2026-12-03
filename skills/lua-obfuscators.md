---
name: lua-obfuscators
description: Recognise and unwrap MoonSec, IronBrew, Prometheus, Luraph and generic Lua loaders; step-by-step recipes with the built-in kryptx tools.
---
# Lua obfuscators: identify, unwrap, verify

## Workflow (always in this order)
1. `kryptx inspect <f>` - detects Lua source/bytecode, the obfuscator and loader style.
2. `kryptx deobf <f>` - peels `loadstring` layers, runs the hooked Lua runner when the payload only exists at runtime, writes `<f>.deobf.lua`.
3. `kryptx clean <f.deobf.lua>` - folds constants, removes dead `if false` branches and renames junk locals (`l_1_0`, `IIlI`, `_0x..`) to `varN`; read the `.clean.lua` it writes.
4. `kryptx lstrings <f.deobf.lua>` - decodes escaped/base64/hex strings, `string.char` lists, byte tables and single-byte XOR blobs.
5. `kryptx secrets <f.deobf.lua>` - URLs, webhooks, API keys, IPs.
6. `kryptx beautify <f.deobf.lua>` - readable code. Then explain what it does.
7. If still opaque: `lua_hook` on the original (captures every loadstring layer + traces HTTP/API calls), then repeat from step 3 on the deepest layer.

## Fingerprints
- **MoonSec V3**: huge single line, first token `return(function(...)`, a long string of random-looking characters, a `getfenv`/`string.byte` VM loop, few readable identifiers. Payload is bytecode for its own VM: do not try to read it, run it hooked (`lua_hook`) and take the captured `loadstring` layer/trace.
- **IronBrew 2**: header comment-less, `local v0=...` style names, `Stk`, `Inst`, `Env`, `Upvalues` tables, `Wrap(Chunk, Upvalues, Env)(...)`, instruction opcode `if Enum <= 5 then` ladders (binary-search style `if Enum > 63`). Constants table appears near the top as a long `{...}` of strings with `\ddd` escapes: run `lstrings` first, it often shows URLs directly.
- **Prometheus**: readable-ish but renamed locals (`l_1_0`), constant array with an index-shuffle function, `Wrap`/`Vmify` mode adds a VM; strings decoded at runtime by a local function called with numbers. Run hooked, then `lstrings`.
- **Luraph**: `LPH` strings (`LPH!`, `LPH~`, `LPH|`), `loadstring` of a big base-N string, a custom alphabet decoder, VM with `VMTable`. Online deobfuscators fail on current versions; use `lua_hook` and report only what was captured.
- **Simple loaders**: `loadstring(game:HttpGet("url"))()`, `loadstring(base64decode(...))`, `string.reverse`/`gsub` tricks, XOR with a numeric key. These are solved by `deobf` + `decrypt --auto`.

## Techniques
- XOR single byte: `decrypt <f> --method xor --key 0x5a`; `lstrings` already brute-forces one-byte keys.
- RC4/xor-b64: `decrypt <f> --auto` tries the common combinations.
- A table of numbers (e.g. `{104,101,...}`) is almost always text: convert with `string.char`.
- Don't run scripts on the host. `lua_hook` is sandboxed (no os/io), and records instead of executing network calls.

## What to report
Obfuscator name (with the evidence), whether the payload was recovered, the cleaned code file, every URL/key/webhook, and what the script actually does. Say clearly when a VM could only be traced, not devirtualised.
