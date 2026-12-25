import { defineConfig } from "vite-plus";

export default defineConfig({
  lint: {
    options: { typeAware: true, typeCheck: true },
    ignorePatterns: ["references/**"],
  },
  fmt: {
    ignorePatterns: [
      "docs/orbit/RAXZA-Orbit-Tasks-v6.html",
      "docs/orbit/orbit-unified-sidebar.html",
      "orbit-tabbed-workspace.html",
      "references/**",
    ],
  },
  test: {
    include: ["packages/*/src/**/*.test.{ts,tsx}", "apps/*/src/**/*.test.{ts,tsx}"],
  },
});
