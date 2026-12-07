import { Bloom, Icon } from "./Icon";
import { useCallback, useEffect, useRef, useState } from "react";
import type { Bridge, KxEvent, SavedLine, State } from "./types";
import { Folder, item, takeLines, type Item } from "./parse";
import { Rich } from "./Rich";
import { CodeBlock } from "./CodeBlock";

const TOOL_TITLE: Record<string, string> = {
  sh: "run this command",
  write_file: "write this file",
  run_python: "run this Python script",
  install: "install this package",
  download: "download this",
  unzip: "unpack this archive",
  export: "copy this to the output folder",
  setup: "change your Codeo setup",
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

  return (
    <div className="chat">
      <div className="scroll">
        {items.length === 0 && (
          <div className="empty">
            <div className="mark"><Bloom size={54} /></div>
            <h1>How can I help you today?</h1>
            <p className="dim">Working in <code>{state.dir}</code>. I ask before I run a command, write a file or install something.</p>
          </div>
        )}
        {items.map((it) => (
          <div key={it.id} className={`it ${it.kind}`}>
            {it.kind === "step" && <span className="dot"><Icon name="dot" size={14} /></span>}
            {it.kind === "error" && <span className="x"><Icon name="warn" size={16} /></span>}
            {it.kind === "ok" && <span className="check"><Icon name="check" size={16} /></span>}
            {it.kind === "result" ? <pre>{it.text}</pre> : it.kind === "code" ? <CodeBlock code={it.text} lang={it.lang ?? ""} /> : it.kind === "text" ? <Rich text={it.text} /> : <span className="body">{it.text}</span>}
          </div>
        ))}
        {ask && (
          <div className="ask">
            <div className="ask-title">Allow Codeo to {TOOL_TITLE[ask.tool] ?? "do this"}?</div>
            <pre>{ask.what}</pre>
            <div className="ask-buttons">
              <button className="primary" onClick={() => void answer("y")}>Yes (y)</button>
              {ask.tool !== "setup" && <button onClick={() => void answer("a")}>Yes, don't ask again for {ask.tool} (a)</button>}
              <button onClick={() => void answer("n")}>No (n)</button>
            </div>
          </div>
        )}
        {running && !ask && <div className="working"><Bloom size={18} spin /> Working <span className="dim">Esc to stop</span></div>}
        <div ref={bottom} />
      </div>
      {files.length > 0 && (
        <div className="files">
          {files.map((f, i) => (
            <span key={i} className="chip" onClick={() => setFiles(files.filter((_, j) => j !== i))} title="remove">
              {f.split(/[\\/]/).pop()} <Icon name="close" size={12} />
            </span>
          ))}
        </div>
      )}
      <div className="composer">
        <div className="card">
          <textarea
            value={text}
            rows={2}
            placeholder="Message Codeo"
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault();
                void send();
              }
            }}
          />
          <div className="card-row">
            <button className="round ghost" onClick={() => void attach()} title="Attach files" aria-label="Attach files">+</button>
            <button className="pill" onClick={() => void cyclePerm()} title="Click to change"><Icon name="shield" size={14} /> {PERM_LABEL[state.perm]}</button>
            <span className="spacer" />
            <button className="pill" onClick={openSettings}>{state.model}</button>
            {running ? (
              <button className="round dark" onClick={() => void bridge.cancel()} title="Stop (Esc)" aria-label="Stop"><Icon name="stop" /></button>
            ) : (
              <button className="round send" disabled={!text.trim()} onClick={() => void send()} aria-label="Send"><Icon name="send" /></button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
