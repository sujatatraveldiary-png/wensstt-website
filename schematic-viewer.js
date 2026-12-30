
import * as THREE from 'https://esm.sh/three@0.170.0';
import { OrbitControls } from 'https://esm.sh/three@0.170.0/examples/jsm/controls/OrbitControls.js';
import { PointerLockControls } from 'https://esm.sh/three@0.170.0/examples/jsm/controls/PointerLockControls.js';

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
let schematicWorker = null;
let workerSequence = 0;
const workerPending = new Map();
let activeRequest = 0;
let renderer = null;
let scene = null;
let camera = null;
let controls = null;
let povControls = null;
let povActive = false;
let povKeys = new Set();
let model = null;
let animationFrame = null;
let resizeObserver = null;
let autoRotate = true;
let exploded = false;
let visibleLayer = Infinity;
let textureMaps = [];
let currentData = null;
let previousFrameTime = 0;

// --------------------------------------------------
// STATUS OVERLAY
// --------------------------------------------------

function showStatus(message) {
  status.textContent = message;
  status.hidden = false;
  status.style.display = 'grid';
}

function clearStatus() {
  status.textContent = '';
  status.hidden = true;
  status.style.display = 'none';
}

// --------------------------------------------------
// MINECRAFT ASSET CACHE
// --------------------------------------------------

function openAssetDatabase() {
  return new Promise((resolve, reject) => {
    if (!('indexedDB' in window)) {
      reject(new Error('IndexedDB is unavailable.'));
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
    request.onerror = () => reject(request.error);
  });
}

async function readCachedJar(key) {
  let db;

  try {
    db = await openAssetDatabase();

    return await new Promise((resolve, reject) => {
      const tx = db.transaction(IDB_STORE, 'readonly');
      const request = tx.objectStore(IDB_STORE).get(key);

      request.onsuccess = () => resolve(request.result?.bytes || null);
      request.onerror = () => reject(request.error);
    });
  } catch (error) {
    console.warn('Asset cache read failed:', error);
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
      const tx = db.transaction(IDB_STORE, 'readwrite');

      tx.objectStore(IDB_STORE).put({
        key,
        bytes,
        savedAt: Date.now(),
        format: CACHE_FORMAT
      });

      tx.oncomplete = resolve;
      tx.onerror = () => reject(tx.error);
      tx.onabort = () => reject(tx.error);
    });

    return true;
  } catch (error) {
    console.warn('Asset cache write failed:', error);
    return false;
  } finally {
    db?.close();
  }
}

// --------------------------------------------------
// WASM
// --------------------------------------------------

async function loadWasm() {
  if (!wasmPromise) {
    wasmPromise = (async () => {
      const module = await import('./wasm/pkg/render_engine.js');
      await module.default();

      if (typeof module.export_litematic !== 'function') {
        throw new Error('export_litematic is missing. Check the WASM build.');
      }

      return module;
    })().catch(error => {
      wasmPromise = null;
      throw error;
    });
  }

  return wasmPromise;
}


// Run the expensive Rust/WASM model export away from the UI thread.
function exportSchematicInWorker(schematicBytes, clientJarBytes) {
  if (!schematicWorker) {
    schematicWorker = new Worker(new URL('./schematic-worker.js', import.meta.url), { type: 'module' });
    schematicWorker.addEventListener('message', event => {
      const { id, data, error } = event.data || {};
      const pending = workerPending.get(id);
      if (!pending) return;
      workerPending.delete(id);
      if (error) pending.reject(new Error(error));
      else pending.resolve(data);
    });
    schematicWorker.addEventListener('error', event => {
      const message = event.message || 'The background schematic renderer failed.';
      for (const pending of workerPending.values()) pending.reject(new Error(message));
      workerPending.clear();
      schematicWorker?.terminate();
      schematicWorker = null;
    });
  }

  const id = ++workerSequence;
  const schematicBuffer = schematicBytes.buffer.slice(
    schematicBytes.byteOffset,
    schematicBytes.byteOffset + schematicBytes.byteLength
  );
  const clientJarBuffer = clientJarBytes.buffer.slice(
    clientJarBytes.byteOffset,
    clientJarBytes.byteOffset + clientJarBytes.byteLength
  );

  return new Promise((resolve, reject) => {
    workerPending.set(id, { resolve, reject });
    schematicWorker.postMessage(
      { id, schematicBuffer, clientJarBuffer },
      [schematicBuffer, clientJarBuffer]
    );
  });
}

// --------------------------------------------------
// DOWNLOAD WITH PROGRESS
// --------------------------------------------------

async function fetchWithProgress(url, label, requestId) {
  const response = await fetch(url);

  if (!response.ok) {
    throw new Error(`${label} failed (${response.status}).`);
  }

  const total = Number(response.headers.get('content-length')) || 0;

  if (!response.body?.getReader) {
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
      throw new Error('Loading cancelled.');
    }

    chunks.push(value);
    received += value.byteLength;

    const amount = total
      ? `${Math.min(99, Math.round(received / total * 100))}%`
      : `${(received / 1048576).toFixed(1)} MB`;

    showStatus(`${label} · ${amount}`);
  }

  const result = new Uint8Array(received);
  let offset = 0;

  for (const chunk of chunks) {
    result.set(chunk, offset);
    offset += chunk.byteLength;
  }

  return result;
}

// --------------------------------------------------
// MINECRAFT CLIENT JAR
// --------------------------------------------------

async function fetchLatestClientJar(requestId) {
  showStatus('Checking cached Minecraft assets…');

  const manifestBytes = await fetchWithProgress(
    'https://piston-meta.mojang.com/mc/game/version_manifest_v2.json',
    'Checking Minecraft version',
    requestId
  );

  const manifest = JSON.parse(new TextDecoder().decode(manifestBytes));
  const release = manifest.latest.release;
  const versionEntry = manifest.versions.find(v => v.id === release);

  if (!versionEntry) {
    throw new Error('Minecraft release metadata not found.');
  }

  const cacheKey = `${CACHE_FORMAT}:${release}`;
  const cached = await readCachedJar(cacheKey);

  if (requestId !== activeRequest) {
    throw new Error('Loading cancelled.');
  }

  if (cached) {
    showStatus(`Using cached Minecraft ${release} assets…`);
    return new Uint8Array(cached);
  }

  const versionBytes = await fetchWithProgress(
    versionEntry.url,
    'Downloading Minecraft metadata',
    requestId
  );

  const versionData = JSON.parse(new TextDecoder().decode(versionBytes));
  const jarUrl = versionData.downloads?.client?.url;

  if (!jarUrl) {
    throw new Error('Minecraft client URL not found.');
  }

  const jarBytes = await fetchWithProgress(
    jarUrl,
    'Downloading Minecraft client assets',
    requestId
  );

  if (requestId !== activeRequest) {
    throw new Error('Loading cancelled.');
  }

  showStatus('Saving Minecraft assets…');

  const storedBytes = jarBytes.buffer.slice(
    jarBytes.byteOffset,
    jarBytes.byteOffset + jarBytes.byteLength
  );

  await writeCachedJar(cacheKey, storedBytes);

  return jarBytes;
}

// --------------------------------------------------
// VIEWER CONTROLS
// --------------------------------------------------

function makeControls() {
  document.getElementById('rustViewerControls')?.remove();

  const bar = document.createElement('div');
  bar.id = 'rustViewerControls';
  bar.className = 'rust-viewer-controls';

  bar.innerHTML = `
    <button type="button" id="autoRotate">Pause rotation</button>
    <button type="button" id="explodedView">Exploded layers</button>
    <button type="button" id="resetView">Reset view</button>
    <button type="button" id="povMode">Enter Free POV</button>
    <span id="povHint" hidden>
      WASD move · Mouse look · Space up · Shift down · Esc exit
    </span>
    <label class="layer-control">
      Layer
      <input id="layerSlider" type="range" min="0" max="0" value="0">
      <span id="layerValue">All</span>
    </label>
  `;

  mount.before(bar);

  bar.querySelector('#autoRotate').addEventListener('click', event => {
    autoRotate = !autoRotate;
    event.currentTarget.textContent =
      autoRotate ? 'Pause rotation' : 'Start rotation';
  });

  bar.querySelector('#explodedView').addEventListener('click', event => {
    if (povActive) exitPov();

    exploded = !exploded;
    event.currentTarget.classList.toggle('active', exploded);
    updateModelPositions();
  });

  bar.querySelector('#resetView').addEventListener('click', resetView);
  bar.querySelector('#povMode').addEventListener('click', togglePovMode);

  bar.querySelector('#layerSlider').addEventListener('input', event => {
    const value = Number(event.currentTarget.value);
    visibleLayer = value === 0 ? Infinity : value - 1;

    bar.querySelector('#layerValue').textContent =
      value === 0 ? 'All' : String(value);

    updateLayerVisibility();
  });
}

// --------------------------------------------------
// POV BUTTON AND EXIT
// --------------------------------------------------

function updatePovButton() {
  const button = document.getElementById('povMode');
  const hint = document.getElementById('povHint');

  if (button) {
    button.textContent = povActive ? 'Exit Free POV' : 'Enter Free POV';
  }

  if (hint) {
    hint.hidden = !povActive;
  }
}

function exitPov() {
  // Change state before unlocking so the unlock event
  // cannot trigger another exit.
  povActive = false;
  povKeys.clear();

  if (controls) {
    controls.enabled = true;
  }

  if (povControls?.isLocked) {
    povControls.unlock();
  }

  // Force the status overlay completely off.
  clearStatus();

  updatePovButton();
}

// --------------------------------------------------
// THREE.JS SCENE
// --------------------------------------------------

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
    antialias: false,
    alpha: false,
    powerPreference: 'high-performance'
  });

  renderer.setPixelRatio(
    Math.min(window.devicePixelRatio || 1, 1.5)
  );

  renderer.setSize(width, height);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.NoToneMapping;

  mount.replaceChildren(renderer.domElement);

  controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  controls.dampingFactor = 0.065;
  controls.enablePan = true;
  controls.autoRotateSpeed = 1.25;

  povControls = new PointerLockControls(
    camera,
    renderer.domElement
  );

  povControls.addEventListener('unlock', () => {
    if (povActive) {
      exitPov();
    }
  });

  scene.add(
    new THREE.HemisphereLight(0xffffff, 0x69766c, 2)
  );

  const key = new THREE.DirectionalLight(0xffffff, 2);
  key.position.set(100, 160, 120);
  scene.add(key);

  const fill = new THREE.DirectionalLight(0xffffff, 0.65);
  fill.position.set(-100, 60, -80);
  scene.add(fill);

  scene.add(
    new THREE.GridHelper(200, 40, 0x52675b, 0x34483d)
  );

  resizeObserver = new ResizeObserver(resizeScene);
  resizeObserver.observe(mount);

  previousFrameTime = 0;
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
      if (object.isMesh) {
        object.geometry.dispose();
      }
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
  if (animationFrame) {
    cancelAnimationFrame(animationFrame);
  }

  animationFrame = null;

  if (povControls?.isLocked) {
    povControls.unlock();
  }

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
  povControls = null;
  povActive = false;
  povKeys.clear();
}

function animate() {
  if (!renderer || !scene || !camera) return;

  animationFrame = requestAnimationFrame(animate);

  const now = performance.now();

  const delta = previousFrameTime
    ? Math.min((now - previousFrameTime) / 1000, 0.05)
    : 0;

  previousFrameTime = now;

  if (povActive && povControls?.isLocked) {
    updatePovMovement(delta);
  }

  if (controls && !povActive) {
    controls.autoRotate = autoRotate;
    controls.update();
  }

  renderer.render(scene, camera);
}

// --------------------------------------------------
// CREATIVE FREE POV
// --------------------------------------------------


function togglePovMode() {
  if (!camera || !renderer || !controls || !povControls) {
    return;
  }

  if (povActive) {
    exitPov();
    return;
  }

  if (exploded) {
    exploded = false;
    updateModelPositions();

    document
      .getElementById('explodedView')
      ?.classList.remove('active');
  }

  autoRotate = false;

  const height = currentData?.height || 1;

  camera.position.set(
    0,
    -height / 2 + 1.7,
    0
  );

  controls.enabled = false;
  povActive = true;
  povKeys.clear();

  updatePovButton();

  // Do not show the dark status overlay in POV mode.
  clearStatus();

  // Capture mouse for first-person camera movement.
  povControls.lock();
}


function updatePovMovement(delta) {
  if (!povControls?.isLocked || !camera || !currentData) {
    return;
  }

  const speed = 9;

  const forward =
    Number(povKeys.has('KeyW')) -
    Number(povKeys.has('KeyS'));

  const strafe =
    Number(povKeys.has('KeyD')) -
    Number(povKeys.has('KeyA'));

  const vertical =
    Number(povKeys.has('Space')) -
    Number(
      povKeys.has('ShiftLeft') ||
      povKeys.has('ShiftRight')
    );

  const direction = new THREE.Vector3();

  camera.getWorldDirection(direction);
  direction.y = 0;

  if (direction.lengthSq() > 0) {
    direction.normalize();
  }

  const right = new THREE.Vector3()
    .crossVectors(direction, camera.up)
    .normalize();

  const movement = new THREE.Vector3()
    .addScaledVector(direction, forward)
    .addScaledVector(right, strafe);

  if (movement.lengthSq() > 1) {
    movement.normalize();
  }

  povControls.moveForward(
    movement.dot(direction) * speed * delta
  );

  povControls.moveRight(
    movement.dot(right) * speed * delta
  );

  camera.position.y += vertical * speed * delta;

  // Creative flight: no gravity or collision.
  const limit = Math.max(
    currentData.width,
    currentData.height,
    currentData.depth,
    1
  ) * 1.5;

  camera.position.x = THREE.MathUtils.clamp(
    camera.position.x,
    -limit,
    limit
  );

  camera.position.y = THREE.MathUtils.clamp(
    camera.position.y,
    -limit,
    limit
  );

  camera.position.z = THREE.MathUtils.clamp(
    camera.position.z,
    -limit,
    limit
  );
}

function onPovKeyDown(event) {
  if (!povActive || !povControls?.isLocked) {
    return;
  }

  const keys = [
    'KeyW',
    'KeyA',
    'KeyS',
    'KeyD',
    'Space',
    'ShiftLeft',
    'ShiftRight'
  ];

  if (keys.includes(event.code)) {
    event.preventDefault();
    povKeys.add(event.code);
  }
}

function onPovKeyUp(event) {
  povKeys.delete(event.code);
}

window.addEventListener('keydown', onPovKeyDown);
window.addEventListener('keyup', onPovKeyUp);

window.addEventListener('blur', () => {
  povKeys.clear();
});

// --------------------------------------------------
// TEXTURES
// --------------------------------------------------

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

// --------------------------------------------------
// MESH GENERATION
// --------------------------------------------------


function clipPolygonAtY(polygon, boundary, keepAbove) {
  if (!polygon.length) return [];
  const output = [];
  const inside = vertex => keepAbove
    ? vertex.y >= boundary - 1e-7
    : vertex.y <= boundary + 1e-7;

  for (let i = 0; i < polygon.length; i++) {
    const current = polygon[i];
    const next = polygon[(i + 1) % polygon.length];
    const currentInside = inside(current);
    const nextInside = inside(next);

    if (currentInside && nextInside) {
      output.push(next);
    } else if (currentInside && !nextInside) {
      const t = (boundary - current.y) / (next.y - current.y);
      output.push(interpolateVertex(current, next, t));
    } else if (!currentInside && nextInside) {
      const t = (boundary - current.y) / (next.y - current.y);
      output.push(interpolateVertex(current, next, t));
      output.push(next);
    }
  }
  return output;
}

function interpolateVertex(a, b, t) {
  return {
    x: a.x + (b.x - a.x) * t,
    y: a.y + (b.y - a.y) * t,
    z: a.z + (b.z - a.z) * t,
    u: a.u + (b.u - a.u) * t,
    v: a.v + (b.v - a.v) * t,
    r: a.r + (b.r - a.r) * t,
    g: a.g + (b.g - a.g) * t,
    b: a.b + (b.b - a.b) * t
  };
}

function addPolygonToBucket(buckets, textureLayer, yLayer, polygon, normal) {
  if (polygon.length < 3) return;
  const key = textureLayer + ':' + yLayer;
  let bucket = buckets.get(key);
  if (!bucket) {
    bucket = {
      layer: textureLayer,
      yLayer,
      positions: [],
      uvs: [],
      colors: [],
      normals: [],
      indices: []
    };
    buckets.set(key, bucket);
  }

  const base = bucket.positions.length / 3;
  for (const vertex of polygon) {
    bucket.positions.push(vertex.x, vertex.y, vertex.z);
    bucket.uvs.push(vertex.u, vertex.v);
    bucket.colors.push(vertex.r, vertex.g, vertex.b);
    bucket.normals.push(normal.x, normal.y, normal.z);
  }
  for (let i = 1; i < polygon.length - 1; i++) {
    bucket.indices.push(base, base + i + 1, base + i);
  }
}

function addQuadToLayerBuckets(buckets, q, textureLayer, data) {
  // Exported quad order is converted to perimeter order, preserving the
  // winding used by the viewer's original two-triangle quad.
  const order = [0, 2, 1, 3];
  const polygon = order.map(index => ({
    x: q.p[index * 3],
    y: q.p[index * 3 + 1],
    z: q.p[index * 3 + 2],
    u: q.uv[index * 2],
    v: q.uv[index * 2 + 1],
    r: q.rgb[index * 3] / 255,
    g: q.rgb[index * 3 + 1] / 255,
    b: q.rgb[index * 3 + 2] / 255
  }));

  const p0 = polygon[0], p1 = polygon[1], p2 = polygon[2];
  const ax = p1.x - p0.x, ay = p1.y - p0.y, az = p1.z - p0.z;
  const bx = p2.x - p0.x, by = p2.y - p0.y, bz = p2.z - p0.z;
  let nx = ay * bz - az * by;
  let ny = az * bx - ax * bz;
  let nz = ax * by - ay * bx;
  const length = Math.hypot(nx, ny, nz) || 1;
  const normal = { x: nx / length, y: ny / length, z: nz / length };

  const minY = Math.min(...polygon.map(v => v.y));
  const maxY = Math.max(...polygon.map(v => v.y));
  const halfHeight = data.height / 2;

  // Horizontal faces sit exactly on a layer boundary. Assign each once
  // to the block side indicated by its normal; never duplicate geometry.
  if (maxY - minY < 1e-6) {
    const boundaryIndex = Math.round(minY + halfHeight);
    const yLayer = normal.y >= 0 ? boundaryIndex - 1 : boundaryIndex;
    if (yLayer >= 0 && yLayer < data.height) {
      addPolygonToBucket(buckets, textureLayer, yLayer, polygon, normal);
    }
    return;
  }

  // Clip each face into every horizontal one-block-high slab it crosses.
  const firstLayer = Math.max(0, Math.floor(minY + halfHeight));
  const lastLayer = Math.min(data.height - 1, Math.floor(maxY + halfHeight));

  for (let yLayer = firstLayer; yLayer <= lastLayer; yLayer++) {
    const lower = yLayer - halfHeight;
    const upper = lower + 1;
    let clipped = clipPolygonAtY(polygon, lower, true);
    clipped = clipPolygonAtY(clipped, upper, false);
    if (clipped.length < 3) continue;

    // Skip zero-area fragments that only touch a slab boundary.
    let area = 0;
    for (let i = 0; i < clipped.length; i++) {
      const p = clipped[i], n = clipped[(i + 1) % clipped.length];
      area += p.x * n.z - n.x * p.z;
    }
    if (Math.abs(area) < 1e-8 && Math.abs(normal.y) > 0.999) continue;
    addPolygonToBucket(buckets, textureLayer, yLayer, clipped, normal);
  }
}

async function addQuadBucket(quads, kind, data, requestId) {
  if (!quads.length) return;
  const buckets = new Map();

  for (const q of quads) {
    addQuadToLayerBuckets(buckets, q, Number(q.layer), data);
  }

  let bucketIndex = 0;
  for (const bucket of buckets.values()) {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.Float32BufferAttribute(bucket.positions, 3));
    geometry.setAttribute('uv', new THREE.Float32BufferAttribute(bucket.uvs, 2));
    geometry.setAttribute('color', new THREE.Float32BufferAttribute(bucket.colors, 3));
    geometry.setAttribute('normal', new THREE.Float32BufferAttribute(bucket.normals, 3));
    geometry.setIndex(bucket.indices);

    const texture = textureMaps[bucket.layer];
    const textureKind = data.textures[bucket.layer]?.kind || 'opaque';
    const isTranslucent = kind === 'translucent' || textureKind === 'translucent';

    const material = new THREE.MeshStandardMaterial({
      map: texture || null,
      vertexColors: true,
      roughness: 0.92,
      metalness: 0,
      side: THREE.DoubleSide,
      transparent: isTranslucent,
      alphaTest: kind === 'opaque' && textureKind === 'cutout' ? 0.45 : 0,
      depthWrite: !isTranslucent
    });

    const mesh = new THREE.Mesh(geometry, material);
    mesh.userData.yLayer = bucket.yLayer;
    mesh.userData.translucent = kind === 'translucent';
    model.add(mesh);

    if (++bucketIndex % 2 === 0) {
      await new Promise(resolve => requestAnimationFrame(resolve));
      if (requestId !== activeRequest) return;
    }
  }
}

// --------------------------------------------------
// BUILD TEXTURED MODEL
// --------------------------------------------------

async function buildTexturedModel(data, requestId) {
  currentData = data;

model = new THREE.Group();
model.position.y = data.height / 2;
scene.add(model);

  makeTextures(data.textures);

  await addQuadBucket(data.opaque, 'opaque', data, requestId);
  if (requestId !== activeRequest) return;
  await addQuadBucket(data.translucent, 'translucent', data, requestId);
  if (requestId !== activeRequest) return;

  const maxDimension = Math.max(
    data.width,
    data.height,
    data.depth,
    1
  );

const surfaceY = data.height / 2;

controls.target.set(0, surfaceY, 0);

camera.position.set(
  maxDimension * 1.55,
  surfaceY + maxDimension * 1.15,
  maxDimension * 1.55
);

  camera.near = Math.max(
    0.05,
    maxDimension / 1000
  );

  camera.far = maxDimension * 20 + 100;
  camera.updateProjectionMatrix();

  controls.minDistance = Math.max(
    1.5,
    maxDimension * 0.12
  );

  controls.maxDistance = maxDimension * 8;
  controls.update();

  const slider = document.getElementById('layerSlider');

  slider.max = data.height;
  slider.value = 0;

  visibleLayer = Infinity;
  exploded = false;

  updateLayerVisibility();
}

// --------------------------------------------------
// LAYER VISIBILITY
// --------------------------------------------------

function updateLayerVisibility() {
  if (!model) return;

  for (const mesh of model.children) {
    mesh.visible =
      visibleLayer === Infinity ||
      mesh.userData.yLayer <= visibleLayer;
  }
}

// --------------------------------------------------
// EXPLODED VIEW
// --------------------------------------------------

function updateModelPositions() {
  if (!model) return;

  for (const mesh of model.children) {
    mesh.position.y = exploded
      ? mesh.userData.yLayer * 0.12
      : 0;
  }
}

// --------------------------------------------------
// RESET VIEW
// --------------------------------------------------

function resetView() {
  if (!model || !camera || !controls || !currentData) {
    return;
  }

  if (povActive) {
    exitPov();
  }

  const maxDimension = Math.max(
    currentData.width,
    currentData.height,
    currentData.depth,
    1
  );

 const surfaceY = currentData.height / 2;

camera.position.set(
  maxDimension * 1.55,
  surfaceY + maxDimension * 1.15,
  maxDimension * 1.55
);

controls.target.set(0, surfaceY, 0);
  controls.enabled = true;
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

  updatePovButton();
  updateModelPositions();
  updateLayerVisibility();
}

// --------------------------------------------------
// LOAD SCHEMATICS
// --------------------------------------------------

async function openSchematic(file, name, localBytes = null) {
  const requestId = ++activeRequest;

  title.textContent = name || 'Wensstt schematic';
  meta.textContent = file;

  if (!dialog.open) {
    dialog.showModal();
  }

  makeControls();
  destroyScene();
  currentData = null;

  showStatus('Loading schematic…');

  try {
    let schematicBytes;

    if (localBytes instanceof Uint8Array) {
      // User-selected files are read in memory only; no upload request is made.
      schematicBytes = localBytes;
    } else {
      const response = await fetch(
        `Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/schematics/${encodeURIComponent(file)}`
      );

      if (!response.ok) {
        throw new Error(
          `Schematic download failed (${response.status}).`
        );
      }

      schematicBytes = new Uint8Array(await response.arrayBuffer());
    }

    if (requestId !== activeRequest) return;

    const clientJarBytes = await fetchLatestClientJar(requestId);
    if (requestId !== activeRequest) return;

    showStatus('Building the textured model in the background…');
    const data = await exportSchematicInWorker(schematicBytes, clientJarBytes);
    if (requestId !== activeRequest) return;

    showStatus('Preparing 3D scene…');
    await new Promise(resolve => requestAnimationFrame(resolve));
    if (requestId !== activeRequest) return;

    if (
      !Array.isArray(data.opaque) ||
      !Array.isArray(data.translucent) ||
      !Array.isArray(data.textures)
    ) {
      throw new Error(
        'Incomplete textured mesh data. Check the WASM build.'
      );
    }

    createScene();
    await buildTexturedModel(data, requestId);
    if (requestId !== activeRequest) return;

    meta.textContent =
      `${file} · ${Number(data.blockCount).toLocaleString()} blocks · ${data.width} × ${data.height} × ${data.depth} · Minecraft textures`;

    clearStatus();

    if (localBytes instanceof Uint8Array) {
      setCustomUploadStatus(`Loaded ${file} successfully · ${Number(data.blockCount).toLocaleString()} blocks.`);
    }

  } catch (error) {
    if (requestId !== activeRequest) return;

    console.error('Wensstt viewer error:', error);

    showStatus(
      `3D viewer error: ${error.message}`
    );

    meta.textContent =
      'Textured model could not be loaded';

    if (localBytes instanceof Uint8Array) {
      setCustomUploadStatus(`Could not render ${file}: ${error.message}`, true);
    }
  }
}


const customInput = document.getElementById('customSchematicInput');
const customBrowse = document.getElementById('customSchematicBrowse');
const customDrop = document.getElementById('customSchematicDrop');
const customStatus = document.getElementById('customSchematicStatus');
const MAX_CUSTOM_SCHEMATIC_BYTES = 100 * 1024 * 1024;

function setCustomUploadStatus(message, isError = false) {
  if (!customStatus) return;
  customStatus.textContent = message;
  customStatus.classList.toggle('is-error', isError);
}

async function openCustomSchematic(file) {
  if (!file) return;

  if (!/\.litematic$/i.test(file.name)) {
    setCustomUploadStatus('Unsupported format. Please choose a .litematic file.', true);
    return;
  }

  if (file.size === 0) {
    setCustomUploadStatus('That file is empty. Choose a valid Litematica file.', true);
    return;
  }

  if (file.size > MAX_CUSTOM_SCHEMATIC_BYTES) {
    setCustomUploadStatus('This file is larger than 100 MB. Choose a smaller schematic.', true);
    return;
  }

  try {
    setCustomUploadStatus(`Reading ${file.name} · ${(file.size / 1048576).toFixed(1)} MB…`);
    const bytes = new Uint8Array(await file.arrayBuffer());
    setCustomUploadStatus('File ready. Opening the textured 3D viewer…');
    openSchematic(file.name, 'Your custom schematic', bytes);
  } catch (error) {
    console.error('Custom schematic read failed:', error);
    setCustomUploadStatus(`Could not read this file: ${error.message}`, true);
  }
}

customBrowse?.addEventListener('click', () => customInput?.click());
customInput?.addEventListener('change', event => {
  const file = event.target.files?.[0];
  openCustomSchematic(file);
  event.target.value = '';
});

if (customDrop) {
  ['dragenter', 'dragover'].forEach(type => {
    customDrop.addEventListener(type, event => {
      event.preventDefault();
      event.stopPropagation();
      customDrop.classList.add('is-dragging');
    });
  });

  ['dragleave', 'dragend'].forEach(type => {
    customDrop.addEventListener(type, event => {
      event.preventDefault();
      customDrop.classList.remove('is-dragging');
    });
  });

  customDrop.addEventListener('drop', event => {
    event.preventDefault();
    event.stopPropagation();
    customDrop.classList.remove('is-dragging');
    openCustomSchematic(event.dataTransfer?.files?.[0]);
  });
}

// --------------------------------------------------
// EVENTS
// --------------------------------------------------

window.addEventListener('wensstt:open-schematic', event => {
  const {
    file,
    title: schematicTitle
  } = event.detail || {};

  if (file) {
    openSchematic(file, schematicTitle);
  }
});

closeButton.addEventListener('click', () => {
  dialog.close();
});

dialog.addEventListener('click', event => {
  if (event.target === dialog) {
    dialog.close();
  }
});

dialog.addEventListener('close', () => {
  activeRequest++;
  destroyScene();
  currentData = null;

  status.textContent =
    'Choose a schematic and select VIEW 3D.';

  status.hidden = false;
  status.style.display = 'grid';
});
