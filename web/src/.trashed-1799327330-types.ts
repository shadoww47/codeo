export interface State {
  version: string;
  provider: string;
  model: string;
  endpoint: string;
  perm: "ask" | "auto" | "yolo";
  thinking: boolean;
  dir: string;
  needsKey: boolean;
  welcomed: boolean;
  runtime: string;
}

export type KxEvent =
  | { t: "out"; text: string }
  | { t: "ask"; tool: string; what: string }
  | { t: "done"; error?: string };

export interface ChatMeta {
  id: string;
  title: string;
  updated: number;
}

export interface SavedLine {
  k: number;
  t: string;
}

/** Everything the UI needs from the native side. Tauri (desktop), the Android WebView and a browser mock implement it. */
export interface Bridge {
  readonly kind: "tauri" | "android" | "mock";
  state(): Promise<State>;
  set(key: string, value: string): Promise<State>;
  send(prompt: string, files: string[]): Promise<void>;
  cancel(): Promise<void>;
  answer(v: "y" | "a" | "n"): Promise<void>;
  on(cb: (e: KxEvent) => void): () => void;
  chats(): Promise<ChatMeta[]>;
  loadChat(id: string): Promise<SavedLine[]>;
  newChat(): Promise<void>;
  /** skills / plugins / mcp / memory / hooks: returns text to show. */
  ext(action: string, arg?: string): Promise<string>;
  /** HTML of the latest page the agent made (artifact / live preview). */
  preview(): Promise<string>;
  /** Native file picker; returns absolute paths (empty when cancelled). */
  pickFiles(): Promise<string[]>;
}
