import { useEffect, useState } from "react";
import { getBridge } from "./bridge";
import type { Bridge, ChatMeta, SavedLine, State } from "./types";
import { Chat } from "./Chat";
import { Preview } from "./Preview";
import { Settings } from "./Settings";
import { Welcome } from "./Welcome";
import { Bloom, Icon } from "./Icon";

type Tab = "chat" | "preview" | "settings";

export function App() {
  const [bridge, setBridge] = useState<Bridge | null>(null);
  const [state, setState] = useState<State | null>(null);
  const [tab, setTab] = useState<Tab>("chat");
  const [welcomeOpen, setWelcomeOpen] = useState(false);
  const [chatKey, setChatKey] = useState(0);
  const [initial, setInitial] = useState<SavedLine[]>([]);
  const [sideOpen, setSideOpen] = useState(false);
  const [recents, setRecents] = useState<ChatMeta[]>([]);
  const bare = window.location.hash === "#/preview";

  useEffect(() => {
    void getBridge().then(async (b) => {
      setBridge(b);
      const s = await b.state();
      setState(s);
      setWelcomeOpen(!s.welcomed || s.needsKey);
    });
  }, []);

  useEffect(() => {
    if (bridge) void bridge.chats().then(setRecents);
  }, [bridge, chatKey, tab]);

  if (!bridge || !state) return <div className="boot">Starting Codeo...</div>;
  if (bare) return <Preview bridge={bridge} bare />;
  if (welcomeOpen) return <Welcome bridge={bridge} state={state} onState={setState} onDone={() => setWelcomeOpen(false)} />;

  const newChat = async () => {
    await bridge.newChat();
    setInitial([]);
    setChatKey((k) => k + 1);
    setTab("chat");
  };
  const resume = (id: string) => {
    void bridge.loadChat(id).then((lines) => {
      setInitial(lines);
      setChatKey((k) => k + 1);
      setTab("chat");
    });
  };

  return (
    <div className={sideOpen ? "app side-open" : "app"}>
      <aside className="side">
        <div className="brand">
          <span className="mark"><Bloom size={26} /></span>
          <span className="name">Codeo</span>
        </div>
        <button className="nav new" onClick={() => void newChat()}>
          <span className="plus">+</span> New chat
        </button>
        {(["chat", "preview", "settings"] as const).map((t) => (
          <button
            key={t}
            className={tab === t ? "nav on" : "nav"}
            onClick={() => {
              setTab(t);
              setSideOpen(false);
            }}
          >
            {t[0].toUpperCase() + t.slice(1)}
          </button>
        ))}
        <div className="recents-title">Recents</div>
        <div className="recents">
          {recents.length === 0 && <div className="dim small">No chats yet</div>}
          {recents.slice(0, 40).map((c) => (
            <button key={c.id} className="nav recent" onClick={() => resume(c.id)} title={c.title}>
              {c.title || "(untitled)"}
            </button>
          ))}
        </div>
      </aside>
      <div className="scrim" onClick={() => setSideOpen(false)} />
      <div className="content">
        <header>
          <button className="icon menu" onClick={() => setSideOpen(true)} aria-label="Menu"><Icon name="menu" /></button>
          <strong className="title">{tab === "chat" ? "Codeo" : tab[0].toUpperCase() + tab.slice(1)}</strong>
          <button className="icon" onClick={() => void newChat()} aria-label="New chat">+</button>
        </header>
        <main>
          <div className={tab === "chat" ? "pane" : "pane hidden"}>
            <Chat key={chatKey} initial={initial} bridge={bridge} state={state} onState={setState} openSettings={() => setTab("settings")} />
          </div>
          {tab === "preview" && <Preview bridge={bridge} />}
          {tab === "settings" && <Settings bridge={bridge} state={state} onState={setState} onResume={resume} />}
        </main>
      </div>
    </div>
  );
}
