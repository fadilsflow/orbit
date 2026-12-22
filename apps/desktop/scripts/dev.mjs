import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const desktopDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const entry = join(desktopDir, "src", "main.ts");
const electronPath = /** @type {string} */ (require("electron"));
const extraArgs = process.argv.slice(2);

function prepareMacDevApp() {
  const sourceBundle = resolve(electronPath, "..", "..", "..");
  if (!sourceBundle.endsWith(".app") || !existsSync(sourceBundle)) return electronPath;

  const versionFile = join(dirname(sourceBundle), "version");
  const version = existsSync(versionFile) ? readFileSync(versionFile, "utf8").trim() : "unknown";
  const cacheDir = join(desktopDir, ".orbit-dev");
  const appBundle = join(cacheDir, "Orbit.app");
  const stampFile = join(cacheDir, ".version");
  const plistPath = join(appBundle, "Contents", "Info.plist");
  const binaryPath = join(appBundle, "Contents", "MacOS", "Electron");

  const currentStamp = existsSync(stampFile) ? readFileSync(stampFile, "utf8").trim() : "";
  if (!existsSync(binaryPath) || currentStamp !== version) {
    rmSync(appBundle, { recursive: true, force: true });
    mkdirSync(cacheDir, { recursive: true });
    // APFS clonefile keeps copy instant and avoids extra disk usage while leaving node_modules untouched.
    execFileSync("cp", ["-Rc", sourceBundle, appBundle], { stdio: "inherit" });
    for (const [key, value] of [
      ["CFBundleName", "Orbit"],
      ["CFBundleDisplayName", "Orbit"],
      ["CFBundleIdentifier", "com.raxza.orbit.dev"],
    ]) {
      execFileSync("/usr/libexec/PlistBuddy", ["-c", `Set :${key} ${value}`, plistPath], {
        stdio: "inherit",
      });
    }
    execFileSync("/usr/bin/codesign", ["--force", "--sign", "-", appBundle], {
      stdio: "ignore",
    });
    writeFileSync(stampFile, version + "\n", "utf8");
  }

  return binaryPath;
}

const executable = process.platform === "darwin" ? prepareMacDevApp() : electronPath;
const child = spawn(executable, [entry, ...extraArgs], {
  stdio: "inherit",
  env: process.env,
});

for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => {
    if (!child.killed) child.kill(signal);
  });
}

child.on("exit", (code, signal) => {
  if (signal) process.kill(process.pid, signal);
  process.exit(code ?? 0);
});
