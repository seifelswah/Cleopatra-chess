import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri loads the built assets from disk, so everything must be relative.
export default defineConfig({
  base: "./",
  plugins: [react()],
  server: {
    port: 5173,
    strictPort: true,
  },
  build: {
    outDir: "dist",
    target: "es2022",
  },
});
