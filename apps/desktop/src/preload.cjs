const { contextBridge, ipcRenderer, webFrame } = require("electron");

contextBridge.exposeInMainWorld("orbitDesktop", {
  platform: process.platform,
  chooseFolder: () => ipcRenderer.invoke("orbit:choose-folder"),
  pasteTerminal: () => ipcRenderer.invoke("orbit:terminal-clipboard", "paste"),
  copyTerminal: (text) => ipcRenderer.invoke("orbit:terminal-clipboard", "copy", text),
  getZoomFactor: () => webFrame.getZoomFactor(),
  setZoomFactor: (factor) => {
    if (Number.isFinite(factor) && factor >= 0.5 && factor <= 2.5) webFrame.setZoomFactor(factor);
  },
  onZoomShortcut: (callback) => {
    const listener = (_event, step) => {
      if (step === -1 || step === 0 || step === 1) callback(step);
    };
    ipcRenderer.on("orbit:zoom-shortcut", listener);
    return () => ipcRenderer.removeListener("orbit:zoom-shortcut", listener);
  },
  syncWindowChrome: () => ipcRenderer.invoke("orbit:window-chrome"),
  isFullscreen: () => ipcRenderer.invoke("orbit:is-fullscreen"),
  onFullscreenChange: (callback) => {
    const listener = (_event, fullscreen) => callback(Boolean(fullscreen));
    ipcRenderer.on("orbit:fullscreen", listener);
    return () => ipcRenderer.removeListener("orbit:fullscreen", listener);
  },
  onZoomChange: (callback) => {
    const listener = (_event, zoomFactor) => callback(Number(zoomFactor));
    ipcRenderer.on("orbit:zoom", listener);
    return () => ipcRenderer.removeListener("orbit:zoom", listener);
  },
  onOpenSettings: (callback) => {
    const listener = () => callback();
    ipcRenderer.on("orbit:open-settings", listener);
    return () => ipcRenderer.removeListener("orbit:open-settings", listener);
  },
});
