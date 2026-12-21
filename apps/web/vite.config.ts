import tailwindcss from "@tailwindcss/vite";
import { defineConfig, type PluginOption } from "vite-plus";

export default defineConfig({
  // Tailwind declares upstream Vite plugin types. Vite+ exposes the same plugin hooks.
  plugins: [tailwindcss() as unknown as PluginOption],
  server: {
    host: "127.0.0.1",
    port: Number(process.env.ORBIT_WEB_PORT ?? 5173),
    strictPort: true,
    headers: {
      "Content-Security-Policy":
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: https://github.com https://avatars.githubusercontent.com; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'",
    },
    proxy: {
      "/api": {
        target: `http://127.0.0.1:${process.env.ORBIT_SERVER_PORT ?? 4170}`,
        ws: true,
      },
    },
  },
  build: {
    rolldownOptions: {
      checks: { moduleLevelDirective: false },
      output: {
        codeSplitting: {
          groups: [
            { name: "effect-schema", test: /[\\/]effect[\\/]dist[\\/]/ },
            { name: "react-runtime", test: /[\\/](?:react|react-dom|scheduler)[\\/]/ },
          ],
        },
      },
    },
  },
});
