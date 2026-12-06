import { useState, type ReactNode } from "react";

const KW = new Set(
  `if else for while do switch case default break continue return goto sizeof typedef struct union enum class interface extends implements new delete this super static const final void int long short char float double bool boolean true false null nullptr public private protected virtual override abstract try catch finally throw throws import package namespace using template typename inline async await yield let var function export from as of in instanceof typeof undefined fun val when is object data sealed open lateinit suspend impl trait fn mut pub use mod match loop crate self Self where dyn ref move unsafe func defer go chan map range type string byte rune error any and assert def del elif except global lambda nonlocal not or pass raise with True False None print end local nil then until repeat elseif fi done esac select from where insert into values update set create table drop alter join group order by`.split(/\s+/),
);

/** Colours a code block. Knows comments, strings, numbers and common keywords of most languages. */
export function highlight(code: string, lang: string): ReactNode[] {
  const out: ReactNode[] = [];
  if (lang === "json" || lang === "jsonc") {
    const re = /("(?:\\.|[^"\\])*")(\s*:)?|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|\btrue\b|\bfalse\b|\bnull\b/g;
    let last = 0;
    let m: RegExpExecArray | null;
    let i = 0;
    while ((m = re.exec(code))) {
      if (m.index > last) out.push(code.slice(last, m.index));
      const cls = m[1] ? (m[2] ? "t-fn" : "t-str") : /^(true|false|null)$/.test(m[0]) ? "t-kw" : "t-num";
      out.push(<span key={i++} className={cls}>{m[0]}</span>);
      last = m.index + m[0].length;
    }
    out.push(code.slice(last));
    return out;
  }
  const hash = ["python", "py", "sh", "bash", "zsh", "shell", "yaml", "yml", "toml", "ruby", "rb", "perl", "r", "makefile", "dockerfile", "console", "ps1", "powershell", "elixir"].includes(lang);
  const dash = ["lua", "luau", "sql", "haskell", "hs"].includes(lang);
  const slash = !hash && !dash;
  const re = new RegExp(
    [
      slash ? "\\/\\*[\\s\\S]*?\\*\\/|\\/\\/[^\\n]*" : "",
      hash ? "#[^\\n]*" : "",
      dash ? "--[^\\n]*" : "",
      "\"(?:\\\\.|[^\"\\\\\\n])*\"|'(?:\\\\.|[^'\\\\\\n])*'|`[^`]*`",
      "\\b\\d[\\w.]*",
      "[A-Za-z_$@][\\w$]*",
    ].filter(Boolean).join("|"),
    "g",
  );
  let last = 0;
  let m: RegExpExecArray | null;
  let i = 0;
  while ((m = re.exec(code))) {
    if (m.index > last) out.push(code.slice(last, m.index));
    const t = m[0];
    let cls = "";
    if (t.startsWith("//") || t.startsWith("/*") || (hash && t.startsWith("#")) || (dash && t.startsWith("--"))) cls = "t-com";
    else if (t[0] === '"' || t[0] === "'" || t[0] === "`") cls = "t-str";
    else if (/^\d/.test(t)) cls = "t-num";
    else if (KW.has(t)) cls = "t-kw";
    else if (code[m.index + t.length] === "(") cls = "t-fn";
    out.push(cls ? <span key={i++} className={cls}>{t}</span> : t);
    last = m.index + t.length;
  }
  out.push(code.slice(last));
  return out;
}

export function CodeBlock({ code, lang }: { code: string; lang: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="codewrap">
      <div className="codehead">
        <span>{lang || "code"}</span>
        <button
          className="link"
          onClick={() => {
            void navigator.clipboard?.writeText(code).then(() => {
              setCopied(true);
              setTimeout(() => setCopied(false), 1500);
            });
          }}
        >
          {copied ? "Copied" : "Copy"}
        </button>
      </div>
      <pre className="codeblock">{highlight(code, lang)}</pre>
    </div>
  );
}
