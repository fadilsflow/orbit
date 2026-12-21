import { app, BrowserWindow } from "electron";

const devServerUrl = process.env.ORBIT_WEB_URL ?? "http://127.0.0.1:5173";

function createMainWindow(): void {
  const window = new BrowserWindow({
    width: 1280,
    height: 820,
    title: "Orbit",
    backgroundColor: "#0a0a0c",
    webPreferences: {
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
    },
  });

  window.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  void window.loadURL(devServerUrl);
}

void app.whenReady().then(() => {
  createMainWindow();

  app.on("activate", () => {
    if (BrowserWindow.getAllWindows().length === 0) {
      createMainWindow();
    }
  });
});

app.on("window-all-closed", () => {
  if (process.platform !== "darwin") {
    app.quit();
  }
});
