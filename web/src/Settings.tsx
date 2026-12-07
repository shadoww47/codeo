import { useCallback, useEffect, useState } from "react";
import type { ReactNode } from "react";
import type { Bridge, ChatMeta, State } from "./types";

const PROVIDERS = ["nvidia", "groq", "openrouter", "openai", "apinex", "ollama", "lmstudio", "llamacpp"];

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="field">
      <span>{label}</span>
      {children}
    </label>
  );
}

function Extensions({ bridge }: { bridge: Bridge }) {
  const [out, setOut] = useState("");
  const [src, setSrc] = useState("");
  const [busy, setBusy] = useState(false);
  const run = useCallback(
    async (action: string, arg = "") => {
      if ((action === "plugin-install" || action === "mcp-add") && !window.confirm("This can run code on your computer (Python tools, hooks or MCP servers). Only continue if you trust the source.\n\n" + arg)) return;
      setBusy(true);
      try {
        setOut(await bridge.ext(action, arg));
      } catch (e) {
        setOut(String(e));
      } finally {
        setBusy(false);
      }
    },
    [bridge],
  );
  useEffect(() => void run("skills"), [run]);
  const row = (title: string, list: string, add: string, hint: string, remove?: string) => (
    <div className="ext-row">
      <strong>{title}</strong>
      <button disabled={busy} onClick={() => void run(list)}>List</button>
      <button disabled={busy || !src.trim()} onClick={() => void run(add, src.trim())} title={hint}>Add / install</button>
      {remove && <button disabled={busy || !src.trim()} onClick={() => void run(remove, src.trim())}>Remove</button>}
    </div>
  );
  return (
    <section>
      <h3>Skills, plugins, MCP servers</h3>
      <p className="dim">Type a source or name, then choose what to do. Skill: URL or path. Plugin: user/repo, URL, .zip or folder. MCP: <code>name command args...</code>. You can also just ask the agent in the chat.</p>
      <input className="wide" value={src} placeholder="source or name" onChange={(e) => setSrc(e.target.value)} />
      {row("Skills", "skills", "skill-install", "URL of a SKILL.md / .md file, or a path", "skill-remove")}
      {row("Plugins", "plugins", "plugin-install", "user/repo, GitHub or .zip URL, folder or .zip file", "plugin-remove")}
      {row("MCP servers", "mcp", "mcp-add", "name command [args...]", "mcp-remove")}
      <div className="ext-row">
        <strong>More</strong>
        <button disabled={busy} onClick={() => void run("mcp-tools")}>MCP tools</button>
        <button disabled={busy} onClick={() => void run("hooks")}>Hooks</button>
        <button disabled={busy} onClick={() => void run("memory")}>Memory</button>
        <button disabled={busy} onClick={() => void run("trust")}>Trust this folder</button>
      </div>
      <pre className="out">{busy ? "..." : out}</pre>
    </section>
  );
}

function currentTheme(): "system" | "light" | "dark" {
  try {
    const v = localStorage.getItem("codeo-theme");
    return v === "light" || v === "dark" ? v : "system";
  } catch {
    return "system";
  }
}

export function applyTheme(v: "system" | "light" | "dark", set?: (v: "system" | "light" | "dark") => void): void {
  try {
    localStorage.setItem("codeo-theme", v);
  } catch {
    /* storage can be blocked */
  }
  if (v === "system") document.documentElement.removeAttribute("data-theme");
  else document.documentElement.setAttribute("data-theme", v);
  set?.(v);
}

export function Settings({ bridge, state, onState, onResume }: { bridge: Bridge; state: State; onState: (s: State) => void; onResume: (id: string) => void }) {
  const [chats, setChats] = useState<ChatMeta[]>([]);
  const [key, setKey] = useState("");
  const [model, setModel] = useState(state.model);
  const [dir, setDir] = useState(state.dir);
  const [theme, setTheme] = useState(currentTheme());
  const set = async (k: string, v: string) => onState(await bridge.set(k, v));
  useEffect(() => void bridge.chats().then(setChats), [bridge]);

  return (
    <div className="settings">
      <section>
        <h3>Model & provider</h3>
        <Field label="Provider">
          <select value={state.provider} onChange={(e) => void set("provider", e.target.value)}>
            {PROVIDERS.map((p) => (
              <option key={p}>{p}</option>
            ))}
          </select>
        </Field>
        <Field label="Model">
          <input value={model} onChange={(e) => setModel(e.target.value)} onBlur={() => model !== state.model && void set("model", model)} />
        </Field>
        <Field label="API key">
          <input type="password" value={key} placeholder={state.needsKey ? "not set" : "saved (hidden)"} onChange={(e) => setKey(e.target.value)} onBlur={() => key && void set("api_key", key).then(() => setKey(""))} />
        </Field>
      </section>
      <section>
        <h3>Permissions</h3>
        {(
          [
            ["ask", "Ask before every action (recommended)"],
            ["auto", "Auto-run inside the project folder"],
            ["yolo", "YOLO: no questions, commands anywhere"],
          ] as const
        ).map(([v, label]) => (
          <label key={v} className="radio">
            <input type="radio" checked={state.perm === v} onChange={() => void set("perm", v)} /> {label}
          </label>
        ))}
        <label className="radio">
          <input type="checkbox" checked={state.thinking} onChange={(e) => void set("thinking", e.target.checked ? "1" : "0")} /> Show thinking lines
        </label>
        {bridge.kind === "tauri" && (
          <Field label="Project folder">
            <input className="wide" value={dir} onChange={(e) => setDir(e.target.value)} onBlur={() => dir !== state.dir && void set("dir", dir)} />
          </Field>
        )}
      </section>
      <section>
        <h3>Appearance</h3>
        <div className="themes">
          {(["system", "light", "dark"] as const).map((v) => (
            <button key={v} className={theme === v ? "on" : ""} onClick={() => applyTheme(v, setTheme)}>
              {v[0].toUpperCase() + v.slice(1)}
            </button>
          ))}
        </div>
      </section>
      <Extensions bridge={bridge} />
      <section>
        <h3>Saved chats</h3>
        {chats.length === 0 && <p className="dim">No saved chats yet.</p>}
        {chats.slice(0, 30).map((c) => (
          <button key={c.id} className="chatrow" onClick={() => onResume(c.id)}>
            {c.title || "(untitled)"}
          </button>
        ))}
      </section>
      <section>
        <h3>About</h3>
        <p className="dim">
          Codeo {state.version} - {state.runtime} - {state.provider}
        </p>
      </section>
    </div>
  );
}
