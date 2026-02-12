import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

export default defineConfig({
  plugins: [vue()],
  build: {
    rollupOptions: {
      output: {
        manualChunks: {
          vue: ["vue"],
          tauri: ["@tauri-apps/api/core"],
          codemirror: [
            "@codemirror/state",
            "@codemirror/view",
            "@codemirror/commands",
            "@codemirror/lang-markdown",
            "@codemirror/autocomplete"
          ]
        }
      }
    }
  },
  clearScreen: false,
  server: {
    port: 1421,
    strictPort: true
  }
});
