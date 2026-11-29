//! Consent text and the three legal documents (shown on the Terms & Privacy page).

pub const CONSENT: &str = "Kryptx analyses files locally on this device. No telemetry, no account.\n\n\
• Use it only on software you own or are authorised to analyse.\n\
• Lua is decoded statically; it is only executed if the AI uses lua_hook, in a restricted sandbox.\n\
• Your messages (and any file content the AI reads) go ONLY to the AI provider you configure.\n\
• The AI agent can write and run scripts only inside Kryptx's private sandbox folder; installs need your approval.\n\n\
Open Terms & Privacy in the menu for the full text.";

pub const TERMS: &str = include_str!("../TERMS_OF_SERVICE.md");
pub const PRIVACY: &str = include_str!("../PRIVACY_POLICY.md");
pub const SECURITY: &str = include_str!("../SECURITY.md");
