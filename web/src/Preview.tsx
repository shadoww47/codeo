import { useCallback, useEffect, useState } from "react";
import type { Bridge } from "./types";

/** Live preview of the latest page the agent made. It runs in a sandboxed frame without access to the app. */
export function Preview({ bridge, bare }: { bridge: Bridge; bare?: boolean }) {
  const [html, setHtml] = useState("");
  const [busy, setBusy] = useState(false);
  const load = useCallback(async () => {
    setBusy(true);
    try {
      setHtml(await bridge.preview());
    } finally {
      setBusy(false);
    }
  }, [bridge]);

  useEffect(() => {
    void load();
    return bridge.on((e) => {
      if (e.t === "done") void load();
    });
  }, [bridge, load]);

  return (
    <div className={bare ? "preview bare" : "preview"}>
      <div className="bar">
        <strong>Preview</strong>
        <span className="dim">latest page the agent made</span>
        <span className="spacer" />
        <button onClick={() => void load()} disabled={busy}>{busy ? "..." : "Refresh"}</button>
      </div>
      {html.trim() ? <iframe title="preview" sandbox="allow-scripts" srcDoc={html} /> : <div className="empty"><p>No page yet.</p><p className="dim">Ask Codeo to build a web page or a small app; it appears here.</p></div>}
    </div>
  );
}
