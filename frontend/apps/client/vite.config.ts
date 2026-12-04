import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  publicDir: "../../../assets/icons/end-ship",
  server: {
    host: "0.0.0.0",
    port: 5173,
    strictPort: true,
    // マウントしたディレクトリで変更が届かない環境（Docker Desktop など）では VITE_POLL=1 にする
    watch: { usePolling: process.env.VITE_POLL === "1" },
  },
  test: { environment: "jsdom", globals: true, setupFiles: ["./src/test-setup.ts"] },
});
