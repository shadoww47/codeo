// Copies the static files next to the compiled TypeScript into dist/ (the folder GitHub Pages serves).
import { cpSync, mkdirSync } from "node:fs";
mkdirSync("dist", { recursive: true });
for (const f of ["index.html", "style.css", "favicon.svg", "icon-512.png"]) cpSync(f, `dist/${f}`);
console.log("assembled dist/");
