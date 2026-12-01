# Security & Safety

- All analysis is static; Kryptx never *executes* the scripts it inspects (Lua is decoded, not run).
- The AI agent can only write and run scripts **inside the sandbox folder** (`<app files>/sandbox`), with path checks, output caps and a timeout. Installing a package or tool always requires your explicit approval.
- Report vulnerabilities privately via a GitHub Security Advisory on the repository.
