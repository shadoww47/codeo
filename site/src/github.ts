// Latest release + changelog from the GitHub API (no keys needed, public repo).

export const REPO = "reyanshraw/kryptx";

export interface Release {
  tag_name: string;
  name: string | null;
  body: string | null;
  html_url: string;
  published_at: string;
  assets: { name: string; browser_download_url: string; size: number }[];
}

export async function releases(n = 8): Promise<Release[]> {
  const r = await fetch(`https://api.github.com/repos/${REPO}/releases?per_page=${n}`, {
    headers: { Accept: "application/vnd.github+json" },
  });
  if (!r.ok) throw new Error(`GitHub said ${r.status}`);
  return (await r.json()) as Release[];
}

export function mb(bytes: number): string {
  return (bytes / 1048576).toFixed(1) + " MB";
}

/** Escape text, then turn `code` and **bold** into tags and keep line breaks. */
export function mini(md: string): string {
  const esc = md.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  return esc
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>")
    .replace(/^#+\s*(.*)$/gm, "<b>$1</b>")
    .replace(/^[-*]\s+(.*)$/gm, "• $1")
    .replace(/\n/g, "<br>");
}
