import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { host: "0.0.0.0", port: 5173, strictPort: true },
  test: { environment: "jsdom", globals: true, setupFiles: ["./src/test-setup.ts"] },
});
