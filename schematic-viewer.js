
import * as THREE from 'https://esm.sh/three@0.170.0';
import { OrbitControls } from 'https://esm.sh/three@0.170.0/examples/jsm/controls/OrbitControls.js';

const dialog = document.getElementById('schematicViewer');
const mount = document.getElementById('schematicCanvas');
const status = document.getElementById('viewerStatus');
const title = document.getElementById('viewerTitle');
const meta = document.getElementById('viewerMeta');
const closeButton = document.getElementById('closeViewer');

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

async function loadWasm() {
  if (!wasmPromise) {
    wasmPromise = (async () => {
      const module = await import('./wasm/pkg/render_engine.js');
      await module.default();

      if (typeof module.export_litematic !== 'function') {
        throw new Error('The new export_litematic WASM function is missing. Wait for the GitHub Actions WASM build to finish, then reload the page.');
      }

      return module;
    })().catch(error => {
      wasmPromise = null;
      throw error;
    });
  }

  return wasmPromise;
}

async function fetchLatestClientJar() {
  const manifestResponse = await fetch(
    'https://piston-meta.mojang.com/mc/game/version_manifest_v2.json'
  );

  if (!manifestResponse.ok) {
    throw new Error('Could not download the Minecraft version manifest.');
  }

  const manifest = await manifestResponse.json();
  const release = manifest.latest.release;
  const versionEntry = manifest.versions.find(v => v.id === release);

  if (!versionEntry) {
    throw new Error('Could not find the latest Minecraft release metadata.');
  }

  const versionResponse = await fetch(versionEntry.url);

  if (!versionResponse.ok) {
    throw new Error('Could not download Minecraft release metadata.');
  }

  const versionData = await versionResponse.json();
  const jarUrl = versionData.downloads?.client?.url;

  if (!jarUrl) {
    throw new Error('The Minecraft client JAR URL was not present in release metadata.');
  }

  const jarResponse = await fetch(jarUrl);

  if (!jarResponse.ok) {
    throw new Error(`Minecraft client download failed (${jarResponse.status}).`);
  }

  return new Uint8Array(await jarResponse.arrayBuffer());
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

    <label class="layer-control">
      Layer
      <input id="layerSlider" type="range" min="0" max="0" value="0">
      <span id="layerValue">All</span>
    </label>
  `;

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

  scene.add(
    new THREE.HemisphereLight(0xffffff, 0x69766c, 2.0)
  );

  const key = new THREE.DirectionalLight(0xffffff, 2.0);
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
    const bytes = new Uint8Array(layer.rgba);

    const texture = new THREE.DataTexture(
      bytes,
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

    const material = new THREE.MeshStandardMaterial({
      map: texture || null,
      vertexColors: true,
      roughness: 0.92,
      metalness: 0.0,
      side: THREE.DoubleSide,
      transparent:
        kind === 'translucent' ||
        textureKind === 'translucent',
      alphaTest:
        kind === 'opaque' && textureKind === 'cutout'
          ? 0.45
          : 0,
      depthWrite:
        !(kind === 'translucent' || textureKind === 'translucent')
    });

    const mesh = new THREE.Mesh(geometry, material);

    mesh.userData.yLayer = bucket.yLayer;
    mesh.userData.baseY = bucket.yLayer;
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

  const { width, height, depth } = data;
  const maxDimension = Math.max(width, height, depth, 1);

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

  slider.max = height;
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

  if (!dialog.open) {
    dialog.showModal();
  }

  makeControls();
  destroyScene();

  currentData = null;

  showStatus('Loading schematic and Minecraft textures…');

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

    showStatus(
      'Loading Minecraft Java Edition assets (first load may take a little while)…'
    );

    const [wasm, clientJarBytes] = await Promise.all([
      loadWasm(),
      fetchLatestClientJar()
    ]);

    if (requestId !== activeRequest) return;

    showStatus('Building real Minecraft block models and textures…');

    const json = wasm.export_litematic(
      schematicBytes,
      clientJarBytes
    );

    if (requestId !== activeRequest) return;

    const data = JSON.parse(json);

    if (
      !Array.isArray(data.opaque) ||
      !Array.isArray(data.translucent) ||
      !Array.isArray(data.textures)
    ) {
      throw new Error(
        'The WASM export returned incomplete textured mesh data. Rebuild WASM and reload.'
      );
    }

    createScene();
    buildTexturedModel(data);

    meta.textContent =
      `${file} · ${Number(data.blockCount).toLocaleString()} blocks · ${data.width} × ${data.height} × ${data.depth} · Minecraft textures`;

    clearStatus();
  } catch (error) {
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
  if (event.target === dialog) {
    dialog.close();
  }
});

dialog.addEventListener('close', () => {
  activeRequest++;
  destroyScene();
  currentData = null;

  status.hidden = false;
  status.textContent = 'Choose a schematic and select VIEW 3D.';
});
