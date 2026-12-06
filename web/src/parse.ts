/** Turns the engine's text stream into display items. Same line grammar the terminal chat uses. */

export type Kind = "user" | "text" | "step" | "result" | "error" | "thought" | "code" | "ok";

export interface Item {
  id: number;
  kind: Kind;
  text: string;
  lang?: string;
}

let nextId = 1;

export function item(kind: Kind, text: string, lang?: string): Item {
  return { id: nextId++, kind, text, lang };
}

export function classify(line: string): Kind {
  if (line.startsWith("~ ")) return "thought";
  if (line.startsWith("● ")) return "step";
  if (line.startsWith("  └") || line.startsWith("    ")) return "result";
  if (line.startsWith("! ")) return "error";
  if (line.startsWith("✔ ")) return "ok";
  return "text";
}

export function strip(line: string, kind: Kind): string {
  switch (kind) {
    case "thought":
      return line.slice(2);
    case "step":
      return line.slice(2);
    case "result":
      return line.replace(/^ {2}└ ?/, "").replace(/^ {4}/, "");
    case "error":
      return line.slice(2);
    case "ok":
      return line.slice(2);
    default:
      return line;
  }
}

/** Splits a growing buffer into complete lines; the unfinished tail stays in `rest`. */
export function takeLines(buf: string): { lines: string[]; rest: string } {
  const parts = buf.replace(/\r\n/g, "\n").split("\n");
  const rest = parts.pop() ?? "";
  return { lines: parts, rest };
}

/** Folds lines into items: consecutive results join into one block, fenced code becomes a code item. */
export class Folder {
  items: Item[] = [];
  private inCode = false;

  push(line: string): void {
    const last = this.items[this.items.length - 1];
    if (line.trim().startsWith("```")) {
      if (this.inCode) {
        this.inCode = false;
      } else {
        this.inCode = true;
        this.items.push(item("code", "", line.trim().replace(/^```/, "").trim().split(/\s+/)[0]?.toLowerCase() ?? ""));
      }
      return;
    }
    if (this.inCode) {
      const c = this.items[this.items.length - 1];
      c.text += (c.text ? "\n" : "") + line;
      return;
    }
    if (line.trim() === "" && (!last || last.kind !== "text" || last.text === "")) return;
    const kind = classify(line);
    const text = strip(line, kind);
    if (kind === "result" && last && last.kind === "result") {
      last.text += "\n" + text;
    } else if (kind === "text" && last && last.kind === "text") {
      last.text += "\n" + text;
    } else if (kind === "thought" && last && last.kind === "thought") {
      last.text += " " + text;
    } else {
      this.items.push(item(kind, text));
    }
  }
}
