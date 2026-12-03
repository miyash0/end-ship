import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  publicDir: "../../../assets/icons/end-gateway",
  server: {
    host: "0.0.0.0",
    port: 5174,
    strictPort: true,
    // マウントしたディレクトリで変更が届かない環境（Docker Desktop など）では VITE_POLL=1 にする
    watch: { usePolling: process.env.VITE_POLL === "1" },
    // 管理 API は常駐している Gateway に転送する（Host を 127.0.0.1 にするため changeOrigin）
    proxy: {
      "/admin/api": {
        target: process.env.VITE_ADMIN_API ?? "http://127.0.0.1:25591",
        changeOrigin: true,
      },
    },
  },
  test: { environment: "jsdom", globals: true, setupFiles: ["./src/test-setup.ts"] },
});
