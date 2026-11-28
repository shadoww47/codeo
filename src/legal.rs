//! First-launch consent text (also shown by /privacy).

pub const CONSENT: &str = "Kryptx analyses files locally on this device. No telemetry, no account.\n\n\
• Use it only on software you own or are authorised to analyse.\n\
• Lua is decoded statically; it is only executed if the AI uses lua_hook, in a restricted sandbox.\n\
• Your messages (and any file content the AI reads) go ONLY to the AI provider you configure.\n\
• The AI agent can write and run scripts only inside Kryptx's private sandbox folder; installs need /install on.\n\n\
Full text: PRIVACY_POLICY.md, TERMS_OF_SERVICE.md, SECURITY.md in the repository.";
