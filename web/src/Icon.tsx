import type { ReactElement } from "react";

export type IconName = "menu" | "close" | "send" | "stop" | "dot" | "check" | "warn" | "shield" | "chat" | "folder" | "code" | "gear" | "refresh";

const P: Record<IconName, ReactElement> = {
  menu: <><path d="M4 8h16" /><path d="M4 15h10" /></>,
  close: <><path d="M6 6l12 12" /><path d="M18 6L6 18" /></>,
  send: <><path d="M12 19V5" /><path d="M6 11l6-6 6 6" /></>,
  stop: <rect x="6" y="6" width="12" height="12" rx="3" fill="currentColor" stroke="none" />,
  dot: <circle cx="12" cy="12" r="3" fill="currentColor" stroke="none" />,
  check: <path d="M5 12.5l5 5L19 7" />,
  warn: <><path d="M12 4l9 15H3z" /><path d="M12 10v4" /><circle cx="12" cy="16.6" r="1" fill="currentColor" stroke="none" /></>,
  shield: <path d="M12 3l7 3v6l-7 9-7-9V6z" />,
  chat: <><rect x="4" y="4" width="16" height="12" rx="4" /><path d="M8 16v4.5l4.5-4.5" /></>,
  folder: <path d="M3 6h6l2 2.5h10V19H3z" />,
  code: <><path d="M8 7l-5 5 5 5" /><path d="M16 7l5 5-5 5" /><path d="M14 5l-4 14" /></>,
  gear: <><circle cx="12" cy="12" r="3" /><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1" /></>,
  refresh: <><path d="M19 12a7 7 0 1 1-2-5" /><path d="M19 4v4h-4" /></>,
};

export function Icon({ name, size = 20 }: { name: IconName; size?: number }) {
  return (
    <svg className="ico" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {P[name]}
    </svg>
  );
}

/** The Codeo mark: eight soft petals around a centre. */
export function Bloom({ size = 24, spin = false }: { size?: number; spin?: boolean }) {
  return (
    <svg className={"bloom" + (spin ? " spin" : "")} width={size} height={size} viewBox="0 0 48 48" aria-hidden="true">
      {Array.from({ length: 8 }, (_, i) => (
        <ellipse key={i} cx="24" cy="10.5" rx="5.2" ry="8" fill="currentColor" opacity={i % 2 ? 0.78 : 1} transform={`rotate(${i * 45} 24 24)`} />
      ))}
      <circle cx="24" cy="24" r="3.2" fill="#fff" opacity="0.85" />
    </svg>
  );
}
