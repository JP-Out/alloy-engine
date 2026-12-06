import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  build: { assetsInlineLimit: 0 },
  optimizeDeps: { include: ["@radix-ui/react-popover"] },
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
    hmr: false,
    watch: { ignored: ["**/src-tauri/**", "**/crates/**"] },
  },
});
