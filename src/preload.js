'use strict';
const { contextBridge, ipcRenderer } = require('electron');
contextBridge.exposeInMainWorld('island', {
  on: fn => ipcRenderer.on('msg', (_e, m) => fn(m)),
  send: (type, data) => ipcRenderer.send('ui', { type, data })
});
