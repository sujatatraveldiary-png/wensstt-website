import init, { export_litematic } from './wasm/pkg/render_engine.js';

let wasmReady;
self.addEventListener('message', async event => {
  const { id, schematicBuffer, clientJarBuffer } = event.data || {};
  try {
    if (!wasmReady) wasmReady = init();
    await wasmReady;
    const json = export_litematic(new Uint8Array(schematicBuffer), new Uint8Array(clientJarBuffer));
    const data = JSON.parse(json);
    if (!Array.isArray(data.opaque) || !Array.isArray(data.translucent) || !Array.isArray(data.textures)) {
      throw new Error('The renderer returned incomplete model data.');
    }
    self.postMessage({ id, data });
  } catch (error) {
    self.postMessage({ id, error: error?.message || String(error) });
  }
});
