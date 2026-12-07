import type { ReactNode } from "react";

/** Inline markdown-lite (`code`, **bold**) as React nodes. No HTML is ever injected. */
export function inline(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  const re = /(`[^`]+`|\*\*[^*]+\*\*)/g;
  let last = 0;
  let m: RegExpExecArray | null;
  let i = 0;
  while ((m = re.exec(text))) {
    if (m.index > last) out.push(text.slice(last, m.index));
    const tok = m[0];
    out.push(tok.startsWith("`") ? <code key={i++}>{tok.slice(1, -1)}</code> : <strong key={i++}>{tok.slice(2, -2)}</strong>);
    last = m.index + tok.length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

/** A block of answer text: headings, bullets and paragraphs. */
export function Rich({ text }: { text: string }) {
  const lines = text.split("\n");
  return (
    <div className="rich">
      {lines.map((l, i) => {
        const h = /^#{1,3} (.*)/.exec(l);
        if (h) return <h4 key={i}>{inline(h[1])}</h4>;
        const b = /^[-*] (.*)/.exec(l);
        if (b) return <div key={i} className="bullet"><span className="bdot" /> {inline(b[1])}</div>;
        if (l.trim() === "") return <div key={i} className="gap" />;
        return <div key={i}>{inline(l)}</div>;
      })}
    </div>
  );
}
