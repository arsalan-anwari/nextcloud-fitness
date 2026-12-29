import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [svelte(), tailwindcss()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: process.env.TAURI_DEV_HOST,
    watch: { ignored: ["**/src-tauri/**"] }
  },
  build: { target: "esnext", license: { fileName: "licenses.json" } },
  // Vitest empties CSS files by default, and the contrast test reads app.css
  test: { css: true }
});
