import { loadWasm, runWasm, qrSvg, OPS, Op } from "./wasm.js";
import { releases, mb, mini, REPO } from "./github.js";

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const LATEST = `https://github.com/${REPO}/releases/latest`;

function showQr(url: string): void {
  const svg = qrSvg(url);
  $("qr").innerHTML = svg ?? `<span>QR appears once the site is deployed</span>`;
}

async function initDownload(): Promise<void> {
  const info = $("dlinfo"), log = $("changelog");
  try {
    const list = await releases(6);
    if (!list.length) throw new Error("no releases yet");
    const apk = list[0].assets.find((a) => a.name.endsWith(".apk"));
    const url = apk ? apk.browser_download_url : list[0].html_url;
    for (const id of ["dl", "dl2"]) ($(id) as HTMLAnchorElement).href = url;
    info.textContent = `${list[0].tag_name}${apk ? " · " + mb(apk.size) : ""} · released ${list[0].published_at.slice(0, 10)}`;
    showQr(url);
    log.innerHTML = list
      .slice(0, 3)
      .map(
        (r) => `<article class="card"><h3>${r.name || r.tag_name}<small>${r.published_at.slice(0, 10)}</small></h3>
        <p>${mini((r.body || "").slice(0, 260) || "See the release page.")}</p><a href="${r.html_url}">Read more</a></article>`,
      )
      .join("");
  } catch {
    info.textContent = "See GitHub for the latest version.";
    showQr(LATEST);
    log.innerHTML = `<p class="dim">Release notes: <a href="https://github.com/${REPO}/releases">GitHub releases</a>.</p>`;
  }
}

async function initTool(): Promise<boolean> {
  const sel = $<HTMLSelectElement>("op"), inp = $<HTMLTextAreaElement>("in"), out = $<HTMLPreElement>("out"), st = $("wasmst");
  sel.innerHTML = OPS.map((o) => `<option value="${o.op}">${o.name}</option>`).join("");
  const ready = await loadWasm();
  st.textContent = ready ? "Rust / WebAssembly engine loaded" : "Engine not loaded (needs the deployed build).";
  const go = () => {
    const r = runWasm(Number(sel.value) as Op, inp.value);
    if (!r) return void (out.textContent = "engine not loaded");
    out.className = r.ok ? "" : "bad";
    out.textContent = r.ok ? `${r.text}\n\n— ${r.bytes} bytes —\n${r.hex}` : r.text;
  };
  sel.onchange = () => {
    inp.placeholder = OPS[Number(sel.value)].hint;
    go();
  };
  inp.oninput = go;
  inp.placeholder = OPS[0].hint;
  return ready;
}

void initTool().then(initDownload);
