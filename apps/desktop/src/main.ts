import { fileURLToPath } from "node:url";
import {
  app,
  BrowserWindow,
  clipboard,
  dialog,
  ipcMain,
  Menu,
  nativeImage,
  shell,
  type IpcMainInvokeEvent,
  type MenuItemConstructorOptions,
} from "electron";

const APP_NAME = "Orbit";
process.title = APP_NAME;
app.setName(APP_NAME);
if (process.platform === "win32") {
  app.setAppUserModelId("com.raxza.orbit");
}

function sendZoomShortcut(window: BrowserWindow | null, step: -1 | 0 | 1) {
  const contents = window?.webContents;
  if (contents && !contents.isDestroyed() && trusted(contents.getURL())) {
    contents.send("orbit:zoom-shortcut", step);
  }
}

function installApplicationMenu() {
  const isMac = process.platform === "darwin";
  const template: MenuItemConstructorOptions[] = [
    ...(isMac
      ? [
          {
            label: APP_NAME,
            submenu: [
              { role: "about" as const, label: `About ${APP_NAME}` },
              { type: "separator" as const },
              {
                label: "Settings…",
                accelerator: "CmdOrCtrl+,",
                click: () => {
                  const contents = BrowserWindow.getFocusedWindow()?.webContents;
                  if (contents && !contents.isDestroyed() && trusted(contents.getURL())) {
                    contents.send("orbit:open-settings");
                  }
                },
              },
              { type: "separator" as const },
              { role: "services" as const },
              { type: "separator" as const },
              { role: "hide" as const, label: `Hide ${APP_NAME}` },
              { role: "hideOthers" as const },
              { role: "unhide" as const },
              { type: "separator" as const },
              { role: "quit" as const, label: `Quit ${APP_NAME}` },
            ],
          },
        ]
      : []),
    {
      label: "File",
      submenu: [isMac ? { role: "close" } : { role: "quit", label: `Quit ${APP_NAME}` }],
    },
    {
      label: "Edit",
      submenu: [
        { role: "undo" },
        { role: "redo" },
        { type: "separator" },
        { role: "cut" },
        { role: "copy" },
        { role: "paste" },
        { role: "delete" },
        { type: "separator" },
        { role: "selectAll" },
      ],
    },
    {
      label: "View",
      submenu: [
        { role: "reload" },
        { role: "forceReload" },
        { role: "toggleDevTools" },
        { type: "separator" },
        {
          label: "Actual Size",
          accelerator: "CommandOrControl+0",
          click: () => sendZoomShortcut(BrowserWindow.getFocusedWindow(), 0),
        },
        {
          label: "Zoom In",
          accelerator: "CommandOrControl+=",
          click: () => sendZoomShortcut(BrowserWindow.getFocusedWindow(), 1),
        },
        {
          label: "Zoom Out",
          accelerator: "CommandOrControl+-",
          click: () => sendZoomShortcut(BrowserWindow.getFocusedWindow(), -1),
        },
        { type: "separator" },
        { role: "togglefullscreen" },
      ],
    },
    {
      label: "Window",
      submenu: isMac
        ? [{ role: "minimize" }, { role: "zoom" }, { type: "separator" }, { role: "front" }]
        : [{ role: "minimize" }, { role: "zoom" }, { role: "close" }],
    },
  ];
  Menu.setApplicationMenu(Menu.buildFromTemplate(template));
}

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

const TITLEBAR_HEIGHT = 38;
const TRAFFIC_LIGHT_X = 14;
const TRAFFIC_LIGHT_RADIUS = 7;

function syncMacTrafficLights(window: BrowserWindow) {
  if (process.platform !== "darwin" || window.isDestroyed()) return;
  const zoom = window.webContents.getZoomFactor();
  const physicalHeight = Math.max(TITLEBAR_HEIGHT, Math.round(TITLEBAR_HEIGHT * zoom));
  window.setWindowButtonPosition({
    x: TRAFFIC_LIGHT_X,
    y: Math.round(physicalHeight / 2 - TRAFFIC_LIGHT_RADIUS),
  });
}

ipcMain.handle("orbit:is-fullscreen", (event, ...args: unknown[]) => {
  const parent = localWindow(event);
  if (args.length !== 0) throw new Error("Fullscreen query denied");
  return parent.isFullScreen();
});

ipcMain.handle("orbit:window-chrome", (event, ...args: unknown[]) => {
  const parent = localWindow(event);
  if (args.length !== 0) throw new Error("Window chrome sync denied");
  syncMacTrafficLights(parent);
  return {
    fullscreen: parent.isFullScreen(),
    zoomFactor: parent.webContents.getZoomFactor(),
  };
});

function createMainWindow(icon: ReturnType<typeof loadAppIcon>) {
  const window = new BrowserWindow({
    width: 1280,
    height: 820,
    minWidth: 360,
    minHeight: 450,
    title: "Orbit",
    backgroundColor: "#181818",
    ...(process.platform === "darwin"
      ? {
          titleBarStyle: "hiddenInset" as const,
          trafficLightPosition: {
            x: TRAFFIC_LIGHT_X,
            y: Math.round(TITLEBAR_HEIGHT / 2 - TRAFFIC_LIGHT_RADIUS),
          },
        }
      : {}),
    ...(icon ? { icon } : {}),
    webPreferences: {
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
      zoomFactor: 1,
      preload: fileURLToPath(new URL("./preload.cjs", import.meta.url)),
    },
  });
  const contents = window.webContents;
  contents.once("dom-ready", () => {
    contents.setZoomLevel(0);
    contents.setZoomFactor(1);
    sendZoom();
  });
  const sendFullscreen = () => {
    syncMacTrafficLights(window);
    if (!contents.isDestroyed() && trusted(contents.getURL())) {
      contents.send("orbit:fullscreen", window.isFullScreen());
    }
  };
  const sendZoom = () => {
    syncMacTrafficLights(window);
    if (!contents.isDestroyed() && trusted(contents.getURL())) {
      contents.send("orbit:zoom", contents.getZoomFactor());
    }
  };
  window.on("enter-full-screen", sendFullscreen);
  window.on("leave-full-screen", sendFullscreen);
  contents.on("did-finish-load", sendZoom);
  contents.on("zoom-changed", sendZoom);
  contents.on("before-input-event", (event, input) => {
    const primary =
      process.platform === "darwin" ? input.meta && !input.control : input.control && !input.meta;
    if (input.type !== "keyDown" || !primary || input.alt || input.isComposing) return;
    const step =
      input.key === "+" || input.key === "="
        ? 1
        : input.key === "-"
          ? -1
          : input.key === "0"
            ? 0
            : null;
    if (step === null || !trusted(contents.getURL())) return;
    event.preventDefault();
    sendZoomShortcut(window, step);
  });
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
  app.setAboutPanelOptions({
    applicationName: APP_NAME,
    applicationVersion: app.getVersion(),
    copyright: "© RAXZA Orbit",
  });
  installApplicationMenu();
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
