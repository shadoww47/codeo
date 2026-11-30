//! Native ELF (.so / executables) analysis via goblin.

use goblin::elf::{dynamic, header, program_header, Elf};

pub fn elf_report(data: &[u8]) -> Result<String, String> {
    let elf = Elf::parse(data).map_err(|e| format!("not a valid ELF: {e}"))?;
    let arch = match elf.header.e_machine {
        header::EM_AARCH64 => "ARM64 (aarch64)",
        header::EM_ARM => "ARM 32-bit",
        header::EM_X86_64 => "x86_64",
        header::EM_386 => "x86",
        _ => "other",
    };
    let kind = match elf.header.e_type {
        header::ET_DYN => "shared object / PIE",
        header::ET_EXEC => "executable (non-PIE)",
        _ => "other",
    };
    let nx = elf.program_headers.iter().find(|p| p.p_type == program_header::PT_GNU_STACK).map_or(false, |p| p.p_flags & program_header::PF_X == 0);
    let relro = elf.program_headers.iter().any(|p| p.p_type == program_header::PT_GNU_RELRO);
    let bind_now = elf.dynamic.as_ref().map_or(false, |d| d.info.flags & dynamic::DF_BIND_NOW != 0 || d.info.flags_1 & dynamic::DF_1_NOW != 0);

    let (mut imports, mut exports) = (Vec::new(), Vec::new());
    for s in elf.dynsyms.iter() {
        let name = elf.dynstrtab.get_at(s.st_name).unwrap_or("");
        if name.is_empty() {
            continue;
        }
        if s.is_import() {
            imports.push(name);
        } else if s.st_value != 0 {
            exports.push(name);
        }
    }
    let canary = imports.contains(&"__stack_chk_fail");
    let stripped = elf.syms.is_empty();
    let mut s = format!(
        "ELF {} · {} · {} sections · entry 0x{:x}\nHardening: PIE={} NX={} RELRO={}{} Canary={} Stripped={}\n",
        arch,
        kind,
        elf.section_headers.len(),
        elf.entry,
        yn(elf.header.e_type == header::ET_DYN),
        yn(nx),
        if relro { "yes" } else { "NO" },
        if relro && bind_now { " (full)" } else { "" },
        yn(canary),
        yn(stripped)
    );
    if !elf.libraries.is_empty() {
        s += &format!("Needed libs: {}\n", elf.libraries.join(", "));
    }
    let jni: Vec<&&str> = exports.iter().filter(|n| n.starts_with("Java_") || **n == "JNI_OnLoad").collect();
    if !jni.is_empty() {
        s += &format!("JNI exports ({}):\n", jni.len());
        for n in jni.iter().take(30) {
            s += &format!("  {n}\n");
        }
    }
    s += &format!("Exports: {} · Imports: {}\n", exports.len(), imports.len());
    let sus = ["ptrace", "fork", "execve", "system", "dlopen", "mprotect", "inotify_init", "__system_property_get", "kill", "socket", "connect"];
    let hit: Vec<&str> = sus.iter().copied().filter(|n| imports.contains(n)).collect();
    if !hit.is_empty() {
        s += &format!("Notable imports: {}\n", hit.join(", "));
    }
    if !exports.is_empty() {
        s += "Some exports: ";
        s += &exports.iter().take(12).copied().collect::<Vec<_>>().join(", ");
        s += "\n";
    }
    Ok(s)
}

fn yn(b: bool) -> &'static str {
    if b { "yes" } else { "NO" }
}
