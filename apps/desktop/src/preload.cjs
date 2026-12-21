const { contextBridge, ipcRenderer } = require("electron");

contextBridge.exposeInMainWorld("orbitDesktop", {
  chooseFolder: () => ipcRenderer.invoke("orbit:choose-folder"),
  pasteTerminal: () => ipcRenderer.invoke("orbit:terminal-clipboard", "paste"),
  copyTerminal: (text) => ipcRenderer.invoke("orbit:terminal-clipboard", "copy", text),
});
