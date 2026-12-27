
import * as THREE from 'https://esm.sh/three@0.170.0';
import { OrbitControls } from 'https://esm.sh/three@0.170.0/examples/jsm/controls/OrbitControls.js';

const dialog = document.getElementById('schematicViewer');
const mount = document.getElementById('schematicCanvas');
const status = document.getElementById('viewerStatus');
const title = document.getElementById('viewerTitle');
const meta = document.getElementById('viewerMeta');
const closeButton = document.getElementById('closeViewer');

const IDB_NAME = 'wensstt-minecraft-assets';
const IDB_VERSION = 1;
const IDB_STORE = 'client-jars';
const CACHE_FORMAT = 'client-jar-v1';

let wasmPromise = null;
let activeRequest = 0;
let renderer = null;
let scene = null;
let camera = null;
let controls = null;
let model = null;
let animationFrame = null;
let resizeObserver = null;
let autoRotate = true;
let exploded = false;
let visibleLayer = Infinity;
let textureMaps = [];
let currentData = null;

function showStatus(message) {
  status.textContent = message;
  status.hidden = false;
}

function clearStatus() {
  status.hidden = true;
}

function openAssetDatabase() {
  return new Promise((resolve, reject) => {
    if (!('indexedDB' in window)) {
      reject(new Error('This browser does not support IndexedDB caching.'));
      return;
    }

    const request = indexedDB.open(IDB_NAME, IDB_VERSION);

    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(IDB_STORE)) {
        db.createObjectStore(IDB_STORE, { keyPath: 'key' });
      }
    };

    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(
      request.error || new Error('Could not open browser asset storage.')
    );
  });
}

async function readCachedJar(key) {
  let db;

  try {
    db = await openAssetDatabase();

    return await new Promise((resolve, reject) => {
      const transaction = db.transaction(IDB_STORE, 'readonly');
      const request = transaction.objectStore(IDB_STORE).get(key);

      request.onsuccess = () => resolve(request.result?.bytes || null);
      request.onerror = () => reject(request.error);
    });
  } catch (error) {
    console.warn('Wensstt: browser cache read failed; will download assets.', error);
    return null;
  } finally {
    db?.close();
  }
}

async function writeCachedJar(key, bytes) {
  let db;

  try {
    db = await openAssetDatabase();

    await new Promise((resolve, reject) => {
      const transaction = db.transaction(IDB_STORE, 'readwrite');

      transaction.objectStore(IDB_STORE).put({
        key,
        bytes,
        savedAt: Date.now(),
        format: CACHE_FORMAT
      });

      transaction.oncomplete = resolve;
      transaction.onerror = () => reject(transaction.error);
      transaction.onabort = () => reject(
        transaction.error || new Error('Cache write was aborted.')
      );
    });

    return true;
  } catch (error) {
    console.warn('Wensstt: could not save Minecraft assets in browser storage.', error);
    return false;
  } finally {
    db?.close();
  }
}

async function loadWasm() {
  if (!wasmPromise) {
    wasmPromise = (async () => {
      const module = await import('./wasm/pkg/render_engine.js');
      await module.default();

      if (typeof module.export_litematic !== 'function') {
        throw new Error(
          'The export_litematic WASM function is missing. Check that the latest WASM build completed successfully.'
        );
      }

      return module;
    })().catch(error => {
      wasmPromise = null;
      throw error;
    });
  }

  return wasmPromise;
}

async function fetchWithProgress(url, label, requestId) {
  const response = await fetch(url);

  if (!response.ok) {
    throw new Error(`${label} download failed (${response.status}).`);
  }

  const total = Number(response.headers.get('content-length')) || 0;

  if (!response.body || !response.body.getReader) {
    return new Uint8Array(await response.arrayBuffer());
  }

  const reader = response.body.getReader();
  const chunks = [];
  let received = 0;

  while (true) {
    const { done, value } = await reader.read();

    if (done) break;

    if (requestId !== activeRequest) {
      await reader.cancel();
      throw new Error('Loading was cancelled because another schematic was opened.');
    }

    chunks.push(value);
    received += value.byteLength;

    if (total > 0) {
      const percent = Math.min(99, Math.round((received / total) * 100));
      showStatus(`${label} · ${percent}%`);
    } else {
      const mb = (received / (1024 * 1024)).toFixed(1);
      showStatus(`${label} · ${mb} MB downloaded`);
    }
  }

  const result = new Uint8Array(received);
  let offset = 0;

  for (const chunk of chunks) {
    result.set(chunk, offset);
    offset += chunk.byteLength;
  }

  return result;
}

async function fetchLatestClientJar(requestId) {
  showStatus('Checking for cached Minecraft assets…');

  const manifestBytes = await fetchWithProgress(
    'https://piston-meta.mojang.com/mc/game/version_manifest_v2.json',
    'Checking Minecraft version',
    requestId
  );

  const manifest = JSON.parse(new TextDecoder().decode(manifestBytes));
  const release = manifest.latest.release;
  const versionEntry = manifest.versions.find(version => version.id === release);

  if (!versionEntry) {
    throw new Error('Could not find the latest Minecraft release metadata.');
  }

  const cacheKey = `${CACHE_FORMAT}:${release}`;
  const cached = await readCachedJar(cacheKey);

  if (requestId !== activeRequest) {
    throw new Error('Loading was cancelled.');
  }

  if (cached) {
    showStatus(`Using cached Minecraft ${release} assets…`);
    return new Uint8Array(cached);
  }

  showStatus(`Downloading Minecraft ${release} metadata…`);

  const versionBytes = await fetchWithProgress(
    versionEntry.url,
    'Downloading Minecraft version metadata',
    requestId
  );

  const versionData = JSON.parse(new TextDecoder().decode(versionBytes));
  const jarUrl = versionData.downloads?.client?.url;

  if (!jarUrl) {
    throw new Error('The Minecraft client JAR URL was not present in release metadata.');
  }

  const jarBytes = await fetchWithProgress(
    jarUrl,
    `Downloading Minecraft ${release} client assets`,
    requestId
  );

  if (requestId !== activeRequest) {
    throw new Error('Loading was cancelled.');
  }

  showStatus('Saving Minecraft assets for next time…');

  const storedBytes = jarBytes.buffer.slice(
    jarBytes.byteOffset,
    jarBytes.byteOffset + jarBytes.byteLength
  );

  await writeCachedJar(cacheKey, storedBytes);

  return jarBytes;
}

function makeControls() {
  document.getElementById('rustViewerControls')?.remove();

  const bar = document.createElement('div');
  bar.id = 'rustViewerControls';
  bar.className = 'rust-viewer-controls';

  bar.innerHTML = `
    <button type="button" id="autoRotate">Pause rotation</button>
    <button type="button" id="explodedView">Exploded layers</button>
    <button type="button" id="resetView">Reset view</button>
    <label class="layer-control">Layer
      <input id="layerSlider" type="range" min="0" max="0" value="0">
      <span id="layerValue">All</span>
    </label>`;

  mount.before(bar);

  bar.querySelector('#autoRotate').addEventListener('click', event => {
    autoRotate = !autoRotate;
    event.currentTarget.textContent = autoRotate
      ? 'Pause rotation'
      : 'Start rotation';
  });

  bar.querySelector('#explodedView').addEventListener('click', event => {
    exploded = !exploded;
    event.currentTarget.classList.toggle('active', exploded);
    updateModelPositions();
  });

  bar.querySelector('#resetView').addEventListener('click', resetView);

  bar.querySelector('#layerSlider').addEventListener('input', event => {
    const value = Number(event.currentTarget.value);
    visibleLayer = value === 0 ? Infinity : value - 1;

    bar.querySelector('#layerValue').textContent =
      value === 0 ? 'All' : String(value);

    updateLayerVisibility();
  });
}

function createScene() {
  destroyScene();

  scene = new THREE.Scene();
  scene.background = new THREE.Color(0x17251f);

  const width = Math.max(1, mount.clientWidth);
  const height = Math.max(1, mount.clientHeight);

  camera = new THREE.PerspectiveCamera(
    42,
    width / height,
    0.1,
    20000
  );

  renderer = new THREE.WebGLRenderer({
    antialias: true,
    alpha: false
  });

  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setSize(width, height);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.NoToneMapping;

  mount.replaceChildren(renderer.domElement);

  controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  controls.dampingFactor = 0.065;
  controls.enablePan = true;
  controls.autoRotate = false;
  controls.autoRotateSpeed = 1.25;

  scene.add(new THREE.HemisphereLight(0xffffff, 0x69766c, 2.0));

  const key = new THREE.DirectionalLight(0xffffff, 2.0);
  key.position.set(100, 160, 120);
  scene.add(key);

  const fill = new THREE.DirectionalLight(0xffffff, 0.65);
  fill.position.set(-100, 60, -80);
  scene.add(fill);

  scene.add(new THREE.GridHelper(200, 40, 0x52675b, 0x34483d));

  resizeObserver = new ResizeObserver(resizeScene);
  resizeObserver.observe(mount);

  animate();
}

function resizeScene() {
  if (!renderer || !camera) return;

  const width = mount.clientWidth;
  const height = mount.clientHeight;

  if (!width || !height) return;

  camera.aspect = width / height;
  camera.updateProjectionMatrix();
  renderer.setSize(width, height);
}

function disposeModelResources() {
  if (model) {
    model.traverse(object => {
      if (object.isMesh) object.geometry.dispose();
    });

    scene?.remove(model);
  }

  model = null;

  for (const texture of textureMaps) {
    texture.dispose();
  }

  textureMaps = [];
}

function destroyScene() {
  if (animationFrame) cancelAnimationFrame(animationFrame);

  animationFrame = null;

  resizeObserver?.disconnect();
  resizeObserver = null;

  disposeModelResources();

  if (renderer) {
    renderer.dispose();
    renderer.domElement.remove();
  }

  renderer = null;
  scene = null;
  camera = null;
  controls = null;
}

function animate() {
  if (!renderer || !scene || !camera) return;

  animationFrame = requestAnimationFrame(animate);

  if (controls) {
    controls.autoRotate = autoRotate;
    controls.update();
  }

  renderer.render(scene, camera);
}

function makeTextures(layers) {
  textureMaps = layers.map(layer => {
    const texture = new THREE.DataTexture(
      new Uint8Array(layer.rgba),
      64,
      64,
      THREE.RGBAFormat,
      THREE.UnsignedByteType
    );

    texture.magFilter = THREE.NearestFilter;
    texture.minFilter = THREE.NearestFilter;
    texture.generateMipmaps = false;
    texture.flipY = false;
    texture.colorSpace = THREE.SRGBColorSpace;
    texture.needsUpdate = true;

    return texture;
  });
}

function addQuadBucket(quads, kind, data) {
  if (!quads.length) return;

  const buckets = new Map();

  for (const q of quads) {
    const layer = Number(q.layer);

    const centerY = (
      q.p[1] + q.p[4] + q.p[7] + q.p[10]
    ) / 4;

    const yLayer = Math.max(
      0,
      Math.min(
        data.height - 1,
        Math.floor(centerY + data.height / 2 + 0.0001)
      )
    );

    const key = `${layer}:${yLayer}`;

    if (!buckets.has(key)) {
      buckets.set(key, {
        layer,
        yLayer,
        quads: []
      });
    }

    buckets.get(key).quads.push(q);
  }

  for (const bucket of buckets.values()) {
    const positions = [];
    const uvs = [];
    const colors = [];
    const indices = [];

    for (const q of bucket.quads) {
      const base = positions.length / 3;

      for (let i = 0; i < 4; i++) {
        positions.push(
          q.p[i * 3],
          q.p[i * 3 + 1],
          q.p[i * 3 + 2]
        );

        uvs.push(
          q.uv[i * 2],
          q.uv[i * 2 + 1]
        );

        colors.push(
          q.rgb[i * 3] / 255,
          q.rgb[i * 3 + 1] / 255,
          q.rgb[i * 3 + 2] / 255
        );
      }

      indices.push(
        base, base + 2, base + 1,
        base, base + 3, base + 2
      );
    }

    const geometry = new THREE.BufferGeometry();

    geometry.setAttribute(
      'position',
      new THREE.Float32BufferAttribute(positions, 3)
    );

    geometry.setAttribute(
      'uv',
      new THREE.Float32BufferAttribute(uvs, 2)
    );

    geometry.setAttribute(
      'color',
      new THREE.Float32BufferAttribute(colors, 3)
    );

    geometry.setIndex(indices);
    geometry.computeVertexNormals();

    const texture = textureMaps[bucket.layer];
    const textureKind = data.textures[bucket.layer]?.kind || 'opaque';

    const isTranslucent =
      kind === 'translucent' ||
      textureKind === 'translucent';

    const material = new THREE.MeshStandardMaterial({
      map: texture || null,
      vertexColors: true,
      roughness: 0.92,
      metalness: 0,
      side: THREE.DoubleSide,
      transparent: isTranslucent,
      alphaTest:
        kind === 'opaque' && textureKind === 'cutout'
          ? 0.45
          : 0,
      depthWrite: !isTranslucent
    });

    const mesh = new THREE.Mesh(geometry, material);

    mesh.userData.yLayer = bucket.yLayer;
    mesh.userData.translucent = kind === 'translucent';

    model.add(mesh);
  }
}

function buildTexturedModel(data) {
  currentData = data;

  model = new THREE.Group();
  scene.add(model);

  makeTextures(data.textures);

  addQuadBucket(data.opaque, 'opaque', data);
  addQuadBucket(data.translucent, 'translucent', data);

  const maxDimension = Math.max(
    data.width,
    data.height,
    data.depth,
    1
  );

  controls.target.set(0, 0, 0);

  camera.position.set(
    maxDimension * 1.55,
    maxDimension * 1.15,
    maxDimension * 1.55
  );

  camera.near = Math.max(0.05, maxDimension / 1000);
  camera.far = maxDimension * 20 + 100;
  camera.updateProjectionMatrix();

  controls.minDistance = Math.max(1.5, maxDimension * 0.12);
  controls.maxDistance = maxDimension * 8;
  controls.update();

  const slider = document.getElementById('layerSlider');

  slider.max = data.height;
  slider.value = 0;

  visibleLayer = Infinity;
  exploded = false;

  updateLayerVisibility();
}

function updateLayerVisibility() {
  if (!model) return;

  for (const mesh of model.children) {
    mesh.visible =
      visibleLayer === Infinity ||
      mesh.userData.yLayer <= visibleLayer;
  }
}

function updateModelPositions() {
  if (!model) return;

  for (const mesh of model.children) {
    mesh.position.y = exploded
      ? mesh.userData.yLayer * 0.12
      : 0;
  }
}

function resetView() {
  if (!model || !camera || !controls || !currentData) return;

  const maxDimension = Math.max(
    currentData.width,
    currentData.height,
    currentData.depth,
    1
  );

  camera.position.set(
    maxDimension * 1.55,
    maxDimension * 1.15,
    maxDimension * 1.55
  );

  controls.target.set(0, 0, 0);
  controls.update();

  autoRotate = true;
  exploded = false;
  visibleLayer = Infinity;

  document.getElementById('layerSlider').value = 0;
  document.getElementById('layerValue').textContent = 'All';
  document.getElementById('autoRotate').textContent = 'Pause rotation';

  document
    .getElementById('explodedView')
    .classList.remove('active');

  updateModelPositions();
  updateLayerVisibility();
}

async function openSchematic(file, name) {
  const requestId = ++activeRequest;

  title.textContent = name || 'Wensstt schematic';
  meta.textContent = file;

  if (!dialog.open) dialog.showModal();

  makeControls();
  destroyScene();

  currentData = null;

  showStatus('Loading schematic…');

  try {
    const schematicResponse = await fetch(
      `Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/schematics/${encodeURIComponent(file)}`
    );

    if (!schematicResponse.ok) {
      throw new Error(
        `Schematic download failed (${schematicResponse.status}).`
      );
    }

    const schematicBytes = new Uint8Array(
      await schematicResponse.arrayBuffer()
    );

    if (requestId !== activeRequest) return;

    showStatus('Loading the WASM renderer…');

    const wasm = await loadWasm();

    if (requestId !== activeRequest) return;

    const clientJarBytes = await fetchLatestClientJar(requestId);

    if (requestId !== activeRequest) return;

    showStatus('Building Minecraft block models and textures…');

    await new Promise(resolve =>
      requestAnimationFrame(() => resolve())
    );

    if (requestId !== activeRequest) return;

    const json = wasm.export_litematic(
      schematicBytes,
      clientJarBytes
    );

    if (requestId !== activeRequest) return;

    showStatus('Preparing the 3D scene…');

    await new Promise(resolve =>
      requestAnimationFrame(() => resolve())
    );

    const data = JSON.parse(json);

    if (
      !Array.isArray(data.opaque) ||
      !Array.isArray(data.translucent) ||
      !Array.isArray(data.textures)
    ) {
      throw new Error(
        'The WASM export returned incomplete textured mesh data. Check the WASM build.'
      );
    }

    createScene();
    buildTexturedModel(data);

    meta.textContent =
      `${file} · ${Number(data.blockCount).toLocaleString()} blocks · ${data.width} × ${data.height} × ${data.depth} · Minecraft textures`;

    clearStatus();

  } catch (error) {
    if (requestId !== activeRequest) return;

    console.error('Wensstt textured 3D viewer error:', error);

    showStatus(`3D viewer error: ${error.message}`);
    meta.textContent = 'Textured model could not be loaded';
  }
}

window.addEventListener('wensstt:open-schematic', event => {
  const { file, title: schematicTitle } = event.detail || {};

  if (file) {
    openSchematic(file, schematicTitle);
  }
});

closeButton.addEventListener('click', () => dialog.close());

dialog.addEventListener('click', event => {
  if (event.target === dialog) dialog.close();
});

dialog.addEventListener('close', () => {
  activeRequest++;
  destroyScene();
  currentData = null;

  status.hidden = false;
  status.textContent = 'Choose a schematic and select VIEW 3D.';
});
