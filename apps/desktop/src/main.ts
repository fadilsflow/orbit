import { fileURLToPath } from "node:url";
import {
  app,
  BrowserWindow,
  clipboard,
  dialog,
  ipcMain,
  nativeImage,
  shell,
  type IpcMainInvokeEvent,
} from "electron";

function loadAppIcon() {
  const iconFile =
    process.platform === "darwin"
      ? "black-macos-1024.png"
      : process.platform === "win32"
        ? "orbit-black-windows.ico"
        : "black-universal-1024.png";
  const icon = nativeImage.createFromPath(
    fileURLToPath(new URL(`../../../assets/prod/${iconFile}`, import.meta.url)),
  );
  return icon.isEmpty() ? null : icon;
}

const orbitUrl = new URL(process.env.ORBIT_WEB_URL ?? "http://127.0.0.1:5173");
if (
  orbitUrl.protocol !== "http:" ||
  !["127.0.0.1", "localhost", "[::1]"].includes(orbitUrl.hostname) ||
  orbitUrl.username ||
  orbitUrl.password
) {
  throw new Error("Orbit desktop requires a loopback HTTP workspace URL");
}

function trusted(url: string) {
  return URL.canParse(url) && new URL(url).origin === orbitUrl.origin;
}

function localWindow(event: IpcMainInvokeEvent) {
  const parent = BrowserWindow.fromWebContents(event.sender);
  if (
    !parent ||
    !event.senderFrame ||
    event.senderFrame !== event.sender.mainFrame ||
    !trusted(event.senderFrame.url)
  )
    throw new Error("Orbit desktop request denied");
  return parent;
}

ipcMain.handle("orbit:choose-folder", async (event, ...args: unknown[]) => {
  const parent = localWindow(event);
  if (args.length !== 0) throw new Error("Folder picker request denied");
  const result = await dialog.showOpenDialog(parent, {
    properties: ["openDirectory"],
    title: "Choose an Orbit project folder",
  });
  return result.canceled ? null : (result.filePaths[0] ?? null);
});

ipcMain.handle("orbit:terminal-clipboard", (event, ...args: unknown[]) => {
  const parent = localWindow(event);
  if (!parent.isFocused())
    throw new Error("Terminal clipboard request requires a focused workspace");
  const [action, text] = args;
  if (action === "paste" && args.length === 1) {
    event.sender.paste();
    return;
  }
  if (
    action === "copy" &&
    args.length === 2 &&
    typeof text === "string" &&
    Buffer.byteLength(text, "utf8") <= 1024 * 1024
  ) {
    return clipboard.writeText(text);
  }
  throw new Error("Invalid terminal clipboard request");
});

function createMainWindow(icon: ReturnType<typeof loadAppIcon>) {
  const window = new BrowserWindow({
    width: 1280,
    height: 820,
    minWidth: 360,
    minHeight: 450,
    title: "Orbit",
    backgroundColor: "#181818",
    ...(icon ? { icon } : {}),
    webPreferences: {
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
      preload: fileURLToPath(new URL("./preload.cjs", import.meta.url)),
    },
  });
  const contents = window.webContents;
  contents.setWindowOpenHandler(({ url }) => {
    if (trusted(contents.getURL()) && /^https?:\/\//i.test(url)) {
      void shell
        .openExternal(url)
        .catch((cause: unknown) => console.error("Could not open Orbit link", cause));
    }
    return { action: "deny" };
  });
  contents.on("will-navigate", (event, url) => {
    if (!trusted(url)) event.preventDefault();
  });
  contents.on("will-redirect", (event, url) => {
    if (!trusted(url)) event.preventDefault();
  });
  contents.on("will-attach-webview", (event) => event.preventDefault());
  contents.session.setPermissionRequestHandler((_contents, _permission, respond) => respond(false));
  contents.session.setPermissionCheckHandler(() => false);
  void window
    .loadURL(orbitUrl.href)
    .catch((cause: unknown) => console.error("Could not load Orbit workspace", cause));
}

void app.whenReady().then(() => {
  const icon = loadAppIcon();
  if (process.platform === "darwin" && icon) {
    app.dock?.setIcon(icon);
  }
  createMainWindow(icon);
  app.on("activate", () => {
    if (BrowserWindow.getAllWindows().length === 0) createMainWindow(icon);
  });
});
app.on("window-all-closed", () => {
  if (process.platform !== "darwin") app.quit();
});
