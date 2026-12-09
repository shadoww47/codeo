import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// base "./" so the same build works from Tauri's asset protocol and from Android's file:///android_asset/.
export default defineConfig({
  base: "./",
  plugins: [react()],
  build: { outDir: "dist", target: "es2020", chunkSizeWarningLimit: 900 },
});
