//! One-file Markdown report: identification, hashes, type-specific analysis, strings.

use crate::{apk, binfo, lua_inspector, native, tools, util};
use std::path::Path;

fn fence(s: &str) -> String {
    format!("```\n{}\n```\n\n", s.trim_end())
}

pub fn build(path: &Path, with_run: bool) -> Result<String, String> {
    let data = util::read_file(path)?;
    let kind = binfo::sniff(&data);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut md = format!("# Kryptx report: {name}\n\n");
    md += &format!("- Generated: {} by Kryptx v{}\n- Type: **{}** (`{kind}`)\n- Size: {} bytes\n- Entropy: {:.2} bits/byte\n\n", crate::usage::today(), env!("CARGO_PKG_VERSION"), binfo::describe(kind), data.len(), util::entropy(&data));
    md += &format!("## Hashes\n\n{}", fence(&tools::hashes(&data)));
    md += "## Analysis\n\n";
    match kind {
        "zip" => md += &fence(&apk::report(path)?),
        "elf" => md += &fence(&native::elf_report(&data)?),
        "dex" => md += &fence(&apk::dex_report(&data)),
        "lua-bytecode" | "luajit-bytecode" | "text" => {
            md += &fence(&lua_inspector::inspect(&data).render());
            let (rep, out) = tools::lua_lab_report(&data);
            md += &format!("### Deobfuscation pipeline\n\n{}", fence(&rep));
            if out != data {
                let preview: String = String::from_utf8_lossy(&out).lines().take(60).collect::<Vec<_>>().join("\n");
                md += &format!("### Recovered source (first 60 lines)\n\n```lua\n{preview}\n```\n\n");
            }
            if with_run {
                let r = crate::lua_run::run(&data, 10);
                md += &format!("### Hooked run\n\n{}", fence(&crate::lua_run::report(&r, 10)));
            }
        }
        _ => md += &fence(&binfo::overview(&data)),
    }
    md += &format!("## Strings (first 80)\n\n{}", fence(&binfo::strings_report(&data, 8, 80)));
    md += "---\n_Static analysis report. Verify findings before relying on them; only analyse files you are authorised to examine._\n";
    Ok(md)
}
