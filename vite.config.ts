import { defineConfig } from "vite";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  clearScreen: false,
  build: {
    target: "es2022",
    minify: "esbuild",
    cssCodeSplit: true,
    chunkSizeWarningLimit: 700,
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes("node_modules/pdfjs-dist")) return "vendor-pdf";
          if (
            id.includes("node_modules/react") ||
            id.includes("node_modules/react-dom") ||
            id.includes("node_modules/@xyflow") ||
            id.includes("node_modules/@dagrejs")
          ) {
            return "vendor-flow";
          }
          if (id.includes("node_modules/@tauri-apps")) return "vendor-tauri";
          if (id.includes("src/locales/en")) return "locale-en";
          if (id.includes("src/mobile_features") || id.includes("src/liquid_glass")) {
            return "ui-runtime";
          }
        },
      },
    },
  },
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
});
