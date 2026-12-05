import { useEffect, useState } from "react";
import { getBridge } from "./bridge";
import type { Bridge, SavedLine, State } from "./types";
import { Chat } from "./Chat";
import { Preview } from "./Preview";
import { Settings } from "./Settings";
import { Welcome } from "./Welcome";

type Tab = "chat" | "preview" | "settings";

export function App() {
  const [bridge, setBridge] = useState<Bridge | null>(null);
  const [state, setState] = useState<State | null>(null);
  const [tab, setTab] = useState<Tab>("chat");
  const [welcomeOpen, setWelcomeOpen] = useState(false);
  const [chatKey, setChatKey] = useState(0);
  const [initial, setInitial] = useState<SavedLine[]>([]);
  const bare = window.location.hash === "#/preview";

  useEffect(() => {
    void getBridge().then(async (b) => {
      setBridge(b);
      const s = await b.state();
      setState(s);
      setWelcomeOpen(!s.welcomed || s.needsKey);
    });
  }, []);

  if (!bridge || !state) return <div className="boot">Starting Kryptx…</div>;
  if (bare) return <Preview bridge={bridge} bare />;
  if (welcomeOpen) return <Welcome bridge={bridge} state={state} onState={setState} onDone={() => setWelcomeOpen(false)} />;

  return (
    <div className="app">
      <header>
        <span className="logo">{"{ ||| }"}</span>
        <strong>Kryptx</strong>
        <nav>
          {(["chat", "preview", "settings"] as const).map((t) => (
            <button key={t} className={tab === t ? "tab on" : "tab"} onClick={() => setTab(t)}>
              {t[0].toUpperCase() + t.slice(1)}
            </button>
          ))}
        </nav>
      </header>
      <main>
        <div className={tab === "chat" ? "pane" : "pane hidden"}>
          <Chat key={chatKey} initial={initial} bridge={bridge} state={state} onState={setState} openSettings={() => setTab("settings")} />
        </div>
        {tab === "preview" && <Preview bridge={bridge} />}
        {tab === "settings" && (
          <Settings
            bridge={bridge}
            state={state}
            onState={setState}
            onResume={(id) => {
              void bridge.loadChat(id).then((lines) => {
                setInitial(lines);
                setChatKey((k) => k + 1);
                setTab("chat");
              });
            }}
          />
        )}
      </main>
    </div>
  );
}
