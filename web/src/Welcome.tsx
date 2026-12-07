import { Bloom } from "./Icon";
import { useState } from "react";
import type { Bridge, State } from "./types";

const OPTIONS: [string, string, boolean][] = [
  ["nvidia", "NVIDIA NIM - API key, free tier available", true],
  ["groq", "Groq - API key, very fast", true],
  ["openrouter", "OpenRouter - API key, many models", true],
  ["openai", "OpenAI - API key", true],
  ["ollama", "Ollama - local model, no key", false],
  ["lmstudio", "LM Studio - local model, no key", false],
];

export function Welcome({ bridge, onState, onDone }: { bridge: Bridge; state?: State; onState: (s: State) => void; onDone: () => void }) {
  const [provider, setProvider] = useState<string | null>(null);
  const [key, setKey] = useState("");
  const needsKey = OPTIONS.find((o) => o[0] === provider)?.[2] ?? false;

  const finish = async () => {
    if (provider) {
      await bridge.set("provider", provider);
      if (needsKey && key.trim()) await bridge.set("api_key", key.trim());
    }
    onState(await bridge.set("welcomed", "1"));
    onDone();
  };

  return (
    <div className="welcome">
      <div className="mark"><Bloom size={54} /></div>
      <h1>Welcome to Codeo</h1>
      <p>Codeo is an AI coding assistant that works in a folder on your computer. It runs on your own API key, or on a model on this device.</p>
      <h3>How do you want to connect?</h3>
      <div className="choices">
        {OPTIONS.map(([id, label]) => (
          <button key={id} className={provider === id ? "choice on" : "choice"} onClick={() => setProvider(id)}>
            {label}
          </button>
        ))}
      </div>
      {needsKey && <input className="wide" type="password" autoFocus placeholder={`${provider} API key (stored on this device)`} value={key} onChange={(e) => setKey(e.target.value)} />}
      <div className="row">
        <button className="primary" disabled={!!provider && needsKey && !key.trim()} onClick={() => void finish()}>
          {provider ? "Continue" : "Skip for now"}
        </button>
      </div>
    </div>
  );
}
