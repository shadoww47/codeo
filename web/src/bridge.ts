import type { Bridge, ChatMeta, KxEvent, SavedLine, State } from "./types";

type Listener = (e: KxEvent) => void;

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
    /** Android: methods exposed with @JavascriptInterface; every one takes and returns strings. */
    KryptxAndroid?: Record<string, (...a: string[]) => string>;
    /** Android calls this with a JSON event. */
    kryptxEvent?: (json: string) => void;
  }
}

// ----------------------------------------------------------------------------- Tauri (desktop)
async function tauri(): Promise<Bridge> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  const listeners = new Set<Listener>();
  await listen<KxEvent>("kx", (e) => listeners.forEach((l) => l(e.payload)));
  return {
    kind: "tauri",
    state: () => invoke<State>("get_state"),
    set: (key, value) => invoke<State>("set_setting", { key, value }),
    send: (prompt, files) => invoke("send", { prompt, files }),
    cancel: () => invoke("cancel"),
    answer: (v) => invoke("answer", { value: v }),
    on: (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    chats: () => invoke<ChatMeta[]>("list_chats"),
    loadChat: (id) => invoke<SavedLine[]>("load_chat", { id }),
    newChat: () => invoke("new_chat"),
    ext: (action, arg) => invoke<string>("ext_cmd", { action, arg: arg ?? "" }),
    preview: () => invoke<string>("preview"),
    pickFiles: async () => {
      const f = await invoke<string>("pick_files").catch(() => "");
      return f ? f.split("\n").filter(Boolean) : [];
    },
  };
}

// ----------------------------------------------------------------------------- Android WebView
function android(): Bridge {
  const api = window.KryptxAndroid!;
  const listeners = new Set<Listener>();
  window.kryptxEvent = (json: string) => {
    try {
      const e = JSON.parse(json) as KxEvent;
      listeners.forEach((l) => l(e));
    } catch {
      /* ignore a malformed event */
    }
  };
  const call = (name: string, ...a: string[]): Promise<string> => Promise.resolve(api[name](...a));
  return {
    kind: "android",
    state: async () => JSON.parse(await call("state")) as State,
    set: async (k, v) => JSON.parse(await call("set", k, v)) as State,
    send: async (p, f) => void (await call("send", p, JSON.stringify(f))),
    cancel: async () => void (await call("cancel")),
    answer: async (v) => void (await call("answer", v)),
    on: (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    chats: async () => JSON.parse(await call("chats")) as ChatMeta[],
    loadChat: async (id) => JSON.parse(await call("loadChat", id)) as SavedLine[],
    newChat: async () => void (await call("newChat")),
    ext: (a, arg) => call("ext", a, arg ?? ""),
    preview: () => call("preview"),
    pickFiles: async () => JSON.parse(await call("pickFiles")) as string[],
  };
}

// ----------------------------------------------------------------------------- browser mock (npm run dev)
function mock(): Bridge {
  const listeners = new Set<Listener>();
  const emit = (e: KxEvent) => listeners.forEach((l) => l(e));
  let st: State = { version: "dev", provider: "nvidia", model: "demo-model", endpoint: "", perm: "ask", thinking: true, dir: "~/project", needsKey: false, welcomed: true, runtime: "mock" };
  return {
    kind: "mock",
    state: async () => st,
    set: async (k, v) => {
      st = { ...st, [k]: v } as State;
      return st;
    },
    send: async (p) => {
      emit({ t: "out", text: "~ thinking about it\n● sh(ls)\n" });
      emit({ t: "ask", tool: "sh", what: "ls -la" });
      setTimeout(() => {
        emit({ t: "out", text: `  └ README.md\n  └ src\nYou asked: ${p}\n` });
        emit({ t: "done" });
      }, 600);
    },
    cancel: async () => emit({ t: "done" }),
    answer: async () => undefined,
    on: (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    chats: async () => [],
    loadChat: async () => [],
    newChat: async () => undefined,
    ext: async (a) => `(mock) ${a}`,
    preview: async () => "<h1 style='font-family:sans-serif'>Preview</h1><p>Pages the agent makes show up here.</p>",
    pickFiles: async () => [],
  };
}

let cached: Promise<Bridge> | null = null;

export function getBridge(): Promise<Bridge> {
  if (!cached) {
    cached = window.__TAURI_INTERNALS__ ? tauri() : window.KryptxAndroid ? Promise.resolve(android()) : Promise.resolve(mock());
  }
  return cached;
}
