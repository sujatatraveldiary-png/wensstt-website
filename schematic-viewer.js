// Wensstt browser-side Rust/WASM schematic renderer.
// Build the Rust crate into ./wasm/pkg with scripts/build-wasm.sh.
const dialog = document.getElementById('schematicViewer');
const mount = document.getElementById('schematicCanvas');
const status = document.getElementById('viewerStatus');
const title = document.getElementById('viewerTitle');
const meta = document.getElementById('viewerMeta');
const closeButton = document.getElementById('closeViewer');
let wasmPromise = null;
let activeRequest = 0;
let current = { file: '', name: '', bytes: null, rotation: 0, jar: null };

function showStatus(message) { status.textContent = message; status.hidden = false; }
function setBusy(message) { showStatus(message); mount.setAttribute('aria-busy', 'true'); }
function clearBusy() { mount.removeAttribute('aria-busy'); status.hidden = true; }

async function loadWasm() {
  if (!wasmPromise) {
    wasmPromise = (async () => {
      const mod = await import('./wasm/pkg/render_engine.js');
      await mod.default();
      if (typeof mod.render_litematic !== 'function') throw new Error('Rust WASM module is missing render_litematic().');
      return mod;
    })().catch(error => { wasmPromise = null; throw error; });
  }
  return wasmPromise;
}

async function loadMinecraftJar() {
  // Minecraft 26.3 is the version expected by the supplied Rust renderer.
  const manifestRes = await fetch('https://piston-meta.mojang.com/mc/game/version_manifest_v2.json');
  if (!manifestRes.ok) throw new Error(`Mojang version manifest request failed (${manifestRes.status}).`);
  const manifest = await manifestRes.json();
  const version = manifest.versions.find(v => v.id === '26.3');
  if (!version) throw new Error('Minecraft client version 26.3 was not found in Mojang’s manifest.');
  const versionRes = await fetch(version.url);
  if (!versionRes.ok) throw new Error(`Minecraft version metadata request failed (${versionRes.status}).`);
  const info = await versionRes.json();
  const jarRes = await fetch(info.downloads.client.url);
  if (!jarRes.ok) throw new Error(`Minecraft client JAR request failed (${jarRes.status}).`);
  return new Uint8Array(await jarRes.arrayBuffer());
}

function controls() {
  let bar = document.getElementById('rustViewerControls');
  if (bar) return bar;
  bar = document.createElement('div');
  bar.id = 'rustViewerControls';
  bar.className = 'rust-viewer-controls';
  bar.innerHTML = `<button type="button" data-turn="-90" aria-label="Rotate left">↶ Rotate</button><button type="button" data-turn="90" aria-label="Rotate right">Rotate ↷</button><label>Render size <select id="rustRenderSize"><option value="512">512 px</option><option value="768" selected>768 px</option><option value="1024">1024 px</option><option value="1536">1536 px</option></select></label>`;
  bar.addEventListener('click', event => {
    const button = event.target.closest('[data-turn]');
    if (!button || !current.bytes) return;
    current.rotation = (current.rotation + Number(button.dataset.turn) + 360) % 360;
    renderCurrent();
  });
  bar.querySelector('#rustRenderSize').addEventListener('change', renderCurrent);
  mount.before(bar);
  return bar;
}

async function renderCurrent() {
  const requestId = activeRequest;
  try {
    setBusy(`Rust/WASM is rendering ${current.name}…`);
    const wasm = await loadWasm();
    if (requestId !== activeRequest) return;
    if (!current.jar) current.jar = await loadMinecraftJar();
    if (requestId !== activeRequest) return;
    const size = Number(document.getElementById('rustRenderSize')?.value || 768);
    const png = wasm.render_litematic(current.bytes, current.jar, current.rotation, size);
    if (requestId !== activeRequest) return;
    const blob = new Blob([png], { type: 'image/png' });
    const url = URL.createObjectURL(blob);
    const old = mount.querySelector('img');
    if (old?.dataset.blobUrl) URL.revokeObjectURL(old.dataset.blobUrl);
    mount.replaceChildren();
    const img = document.createElement('img');
    img.alt = `Minecraft-textured render of ${current.name}, ${current.rotation} degrees`;
    img.src = url;
    img.dataset.blobUrl = url;
    img.className = 'rust-rendered-image';
    mount.append(img);
    meta.textContent = `${current.file} · Rust CPU renderer · ${current.rotation}°`;
    clearBusy();
  } catch (error) {
    if (requestId !== activeRequest) return;
    console.error('RUST WASM ERROR:', error, error.stack);
    showStatus(`Rust/WASM renderer unavailable: ${error.message}. The WASM build must be present at /wasm/pkg/ before this preview can run.`);
    meta.textContent = 'Rust renderer not ready';
  }
}

async function openSchematic(file, name) {
  activeRequest++;
  const requestId = activeRequest;
  current = { file, name: name || 'Wensstt schematic', bytes: null, rotation: 0, jar: null };
  title.textContent = current.name;
  meta.textContent = file;
  if (!dialog.open) dialog.showModal();
  mount.replaceChildren();
  controls();
  setBusy('Loading Litematica schematic…');
  try {
    const response = await fetch(`Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/schematics/${encodeURIComponent(file)}`);
    if (!response.ok) throw new Error(`Could not read schematic file (${response.status}).`);
    current.bytes = new Uint8Array(await response.arrayBuffer());
    if (!current.bytes.length) throw new Error('The schematic file is empty.');
    if (requestId !== activeRequest) return;
    await renderCurrent();
  } catch (error) {
    if (requestId === activeRequest) showStatus(error.message);
  }
}

window.addEventListener('wensstt:open-schematic', event => {
  const { file, title: schematicTitle } = event.detail || {};
  if (file) openSchematic(file, schematicTitle);
});
// Drag to rotate the schematic
let dragStartX = null;
let dragDistance = 0;
let zoom = 1;

mount.addEventListener('pointerdown', event => {
  if (!mount.querySelector('img')) return;
  dragStartX = event.clientX;
  dragDistance = 0;
  mount.setPointerCapture(event.pointerId);
  mount.classList.add('is-dragging');
});

mount.addEventListener('pointermove', event => {
  if (dragStartX === null) return;

  const delta = event.clientX - dragStartX;
  dragDistance += delta;
  dragStartX = event.clientX;

  if (Math.abs(dragDistance) >= 65) {
    current.rotation = (
      current.rotation + (dragDistance < 0 ? 90 : -90) + 360
    ) % 360;

    dragDistance = 0;
    renderCurrent();
  }
});

function stopDragging() {
  dragStartX = null;
  dragDistance = 0;
  mount.classList.remove('is-dragging');
}

mount.addEventListener('pointerup', stopDragging);
mount.addEventListener('pointercancel', stopDragging);

// Scroll to zoom
mount.addEventListener('wheel', event => {
  const img = mount.querySelector('img');
  if (!img) return;

  event.preventDefault();

  zoom = Math.max(
    0.5,
    Math.min(3, zoom + (event.deltaY < 0 ? 0.1 : -0.1))
  );

  img.style.transform = `scale(${zoom})`;
}, { passive: false });
closeButton.addEventListener('click', () => dialog.close());
dialog.addEventListener('click', event => { if (event.target === dialog) dialog.close(); });
dialog.addEventListener('close', () => {
  activeRequest++;
  const img = mount.querySelector('img');
  if (img?.dataset.blobUrl) URL.revokeObjectURL(img.dataset.blobUrl);
  mount.replaceChildren();
  status.hidden = false;
  status.textContent = 'Choose a schematic and select VIEW 3D.';
});
