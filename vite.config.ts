import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  // Otherwise tests see every stylesheet as empty.
  test: { css: true },
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/target/**"] } },
});
