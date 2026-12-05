import { useCallback, useEffect, useRef, useState } from "react";
import type { Bridge, KxEvent, SavedLine, State } from "./types";
import { Folder, item, takeLines, type Item } from "./parse";
import { Rich } from "./Rich";

const TOOL_TITLE: Record<string, string> = {
  sh: "run this command",
  write_file: "write this file",
  run_python: "run this Python script",
  install: "install this package",
  download: "download this",
  unzip: "unpack this archive",
  export: "copy this to the output folder",
  setup: "change your Kryptx setup",
  mcp: "call this MCP tool",
  plugin_tool: "run this plugin tool",
};

const PERM_LABEL = { ask: "Ask before every action", auto: "Auto-run inside the folder", yolo: "YOLO" } as const;
const NEXT = { ask: "auto", auto: "yolo", yolo: "ask" } as const;

interface Ask {
  tool: string;
  what: string;
}

function restore(lines: SavedLine[]): Folder {
  const f = new Folder();
  for (const l of lines) {
    if (l.k === 0) f.items.push(item("user", l.t));
    else f.push(l.t);
  }
  return f;
}

export function Chat({ bridge, state, onState, openSettings, initial }: { bridge: Bridge; state: State; onState: (s: State) => void; openSettings: () => void; initial: SavedLine[] }) {
  const [items, setItems] = useState<Item[]>(() => restore(initial).items);
  const [text, setText] = useState("");
  const [files, setFiles] = useState<string[]>([]);
  const [running, setRunning] = useState(false);
  const [ask, setAsk] = useState<Ask | null>(null);
  const folder = useRef(restore(initial));
  const buf = useRef("");
  const bottom = useRef<HTMLDivElement>(null);

  const flush = useCallback(() => setItems([...folder.current.items]), []);

  useEffect(() => {
    return bridge.on((e: KxEvent) => {
      if (e.t === "out") {
        const { lines, rest } = takeLines(buf.current + e.text);
        buf.current = rest;
        lines.forEach((l) => folder.current.push(l));
        flush();
      } else if (e.t === "ask") {
        setAsk({ tool: e.tool, what: e.what });
      } else if (e.t === "done") {
        if (buf.current.trim()) folder.current.push(buf.current);
        buf.current = "";
        if (e.error) folder.current.items.push(item("error", e.error));
        flush();
        setRunning(false);
        setAsk(null);
      }
    });
  }, [bridge, flush]);

  useEffect(() => {
    bottom.current?.scrollIntoView({ block: "end" });
  }, [items, ask, running]);

  const send = useCallback(async () => {
    const t = text.trim();
    if (!t || running) return;
    folder.current.items.push(item("user", t));
    flush();
    setText("");
    setRunning(true);
    const f = files;
    setFiles([]);
    await bridge.send(t, f);
  }, [text, running, files, bridge, flush]);

  const answer = useCallback(
    async (v: "y" | "a" | "n") => {
      setAsk(null);
      await bridge.answer(v);
    },
    [bridge],
  );

  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      if (ask && !(e.target instanceof HTMLTextAreaElement && e.target.value)) {
        if (e.key === "y" || e.key === "Enter") void answer("y");
        else if (e.key === "a" && ask.tool !== "setup") void answer("a");
        else if (e.key === "n" || e.key === "Escape") void answer("n");
      } else if (e.key === "Escape" && running) {
        void bridge.cancel();
      }
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [ask, running, answer, bridge]);

  const cyclePerm = async () => onState(await bridge.set("perm", NEXT[state.perm]));
  const attach = async () => setFiles([...files, ...(await bridge.pickFiles())]);
  const newChat = async () => {
    await bridge.newChat();
    folder.current = new Folder();
    buf.current = "";
    setItems([]);
  };

  return (
    <div className="chat">
      <div className="scroll">
        {items.length === 0 && (
          <div className="empty">
            <div className="mark">{"{ ||| }"}</div>
            <p>Tell Kryptx what to do in <code>{state.dir}</code>.</p>
            <p className="dim">It asks before it runs a command, writes a file or installs something.</p>
          </div>
        )}
        {items.map((it) => (
          <div key={it.id} className={`it ${it.kind}`}>
            {it.kind === "user" && <span className="prompt">❯</span>}
            {it.kind === "step" && <span className="dot">●</span>}
            {it.kind === "error" && <span className="x">✗</span>}
            {it.kind === "ok" && <span className="check">✔</span>}
            {it.kind === "result" ? <pre>{it.text}</pre> : it.kind === "code" ? <pre className="codeblock">{it.text}</pre> : it.kind === "text" ? <Rich text={it.text} /> : <span className="body">{it.text}</span>}
          </div>
        ))}
        {ask && (
          <div className="ask">
            <div className="ask-title">Allow Kryptx to {TOOL_TITLE[ask.tool] ?? "do this"}?</div>
            <pre>{ask.what}</pre>
            <div className="ask-buttons">
              <button className="primary" onClick={() => void answer("y")}>Yes (y)</button>
              {ask.tool !== "setup" && <button onClick={() => void answer("a")}>Yes, don't ask again for {ask.tool} (a)</button>}
              <button onClick={() => void answer("n")}>No (n)</button>
            </div>
          </div>
        )}
        {running && !ask && <div className="working">✻ Working… <span className="dim">Esc to stop</span></div>}
        <div ref={bottom} />
      </div>
      {files.length > 0 && (
        <div className="files">
          {files.map((f, i) => (
            <span key={i} className="chip" onClick={() => setFiles(files.filter((_, j) => j !== i))} title="remove">
              {f.split(/[\\/]/).pop()} ✕
            </span>
          ))}
        </div>
      )}
      <div className="composer">
        <textarea
          value={text}
          rows={2}
          placeholder="What should Kryptx do?"
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              void send();
            }
          }}
        />
        <div className="composer-row">
          <button onClick={() => void attach()} title="Attach files">＋ File</button>
          <button onClick={() => void newChat()}>New chat</button>
          <span className="spacer" />
          {running ? <button className="danger" onClick={() => void bridge.cancel()}>Stop</button> : <button className="primary" disabled={!text.trim()} onClick={() => void send()}>Send</button>}
        </div>
      </div>
      <div className="status">
        <button className="link" onClick={() => void cyclePerm()} title="Click to change">⏵⏵ {PERM_LABEL[state.perm]}</button>
        <span className="dim"> · {state.model}</span>
        <span className="spacer" />
        <button className="link" onClick={openSettings}>Settings</button>
      </div>
    </div>
  );
}
