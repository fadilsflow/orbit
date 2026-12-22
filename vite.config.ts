import { defineConfig } from "vite-plus";

export default defineConfig({
  lint: { options: { typeAware: true, typeCheck: true } },
  fmt: {
    ignorePatterns: [
      "docs/orbit/reference-prototype.html",
      "docs/orbit/RAXZA-Orbit-Tasks-v6.html",
      "apps/*/dist/**",
      "packages/*/dist/**",
    ],
  },
  test: {
    include: ["packages/*/src/**/*.test.{ts,tsx}", "apps/*/src/**/*.test.{ts,tsx}"],
  },
});
