
import * as THREE from
  'https://cdn.jsdelivr.net/npm/three@0.170.0/build/three.module.js';

import { OrbitControls } from
  'https://cdn.jsdelivr.net/npm/three@0.170.0/examples/jsm/controls/OrbitControls.js';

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
let autoRotate = true;
let exploded = false;
let visibleLayer = Infinity;
let current = { file: '', name: '', bytes: null };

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

      if (typeof module.inspect_litematic !== 'function') {
        throw new Error('The new WASM block-export function is missing. Rebuild WASM first.');
      }

      return module;
    })().catch(error => {
      wasmPromise = null;
      throw error;
    });
  }

  return wasmPromise;
}

function makeControls() {
  let bar = document.getElementById('rustViewerControls');

  if (bar) bar.remove();

  bar = document.createElement('div');
  bar.id = 'rustViewerControls';
  bar.className = 'rust-viewer-controls';

  bar.innerHTML = `
    <button type="button" id="autoRotate">Pause rotation</button>
    <button type="button" id="explodedView">Exploded view</button>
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
    event.target.textContent = autoRotate
      ? 'Pause rotation'
      : 'Start rotation';
  });

  bar.querySelector('#explodedView').addEventListener('click', event => {
    exploded = !exploded;
    event.target.classList.toggle('active', exploded);
    updateModelPositions();
  });

  bar.querySelector('#resetView').addEventListener('click', resetView);

  bar.querySelector('#layerSlider').addEventListener('input', event => {
    const value = Number(event.target.value);
    visibleLayer = value === 0 ? Infinity : value - 1;

    bar.querySelector('#layerValue').textContent =
      value === 0 ? 'All' : String(value);

    updateLayerVisibility();
  });

  return bar;
}

function blockColour(blockName) {
  const name = blockName.toLowerCase();

  const colours = [
    ['water', 0x477fbd],
    ['lava', 0xe66b23],
    ['glass', 0x9bc9dc],
    ['ice', 0x9ed8ed],
    ['leaves', 0x56884b],
    ['grass', 0x719c52],
    ['moss', 0x63834a],
    ['wood', 0x986b42],
    ['log', 0x87613e],
    ['stone', 0x858585],
    ['cobblestone', 0x777777],
    ['deepslate', 0x55545b],
    ['sand', 0xd8c48b],
    ['glass', 0xa4d4e4],
    ['chest', 0xa77a3d],
    ['hopper', 0x62666a],
    ['redstone', 0xa52b2b],
    ['copper', 0xb96c48],
    ['gold', 0xe5bd45],
    ['iron', 0xc4c8c8],
    ['diamond', 0x55d8d0],
    ['emerald', 0x36b66a],
    ['obsidian', 0x30243f],
    ['wool', 0xd8d2c5],
    ['concrete', 0xb4b4b4]
  ];

  for (const [keyword, colour] of colours) {
    if (name.includes(keyword)) return colour;
  }

  let hash = 0;
  for (let i = 0; i < name.length; i++) {
    hash = name.charCodeAt(i) + ((hash << 5) - hash);
  }

  return new THREE.Color(`hsl(${Math.abs(hash) % 360}, 28%, 57%)`);
}

function createScene() {
  destroyScene();

  scene = new THREE.Scene();
  scene.background = new THREE.Color(0x17251f);

  camera = new THREE.PerspectiveCamera(
    45,
    mount.clientWidth / mount.clientHeight,
    0.1,
    10000
  );

  renderer = new THREE.WebGLRenderer({
    antialias: true,
    alpha: false
  });

  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  renderer.setSize(mount.clientWidth, mount.clientHeight);
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;

  mount.replaceChildren(renderer.domElement);

  controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  controls.dampingFactor = 0.07;
  controls.autoRotate = false;
  controls.enablePan = true;

  scene.add(new THREE.HemisphereLight(0xffffff, 0x65736b, 2));

  const light = new THREE.DirectionalLight(0xffffff, 2.2);
  light.position.set(100, 150, 100);
  scene.add(light);

  const grid = new THREE.GridHelper(200, 40, 0x52675b, 0x34483d);
  scene.add(grid);

  const axes = new THREE.AxesHelper(10);
  scene.add(axes);

  window.addEventListener('resize', resizeScene);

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

function destroyScene() {
  if (animationFrame) cancelAnimationFrame(animationFrame);
  animationFrame = null;

  if (renderer) {
    renderer.dispose();
    renderer.domElement.remove();
  }

  renderer = null;
  scene = null;
  camera = null;
  controls = null;
  model = null;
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

function buildVoxelModel(data) {
  const { width, height, depth, palette, blocks } = data;

  model = new THREE.Group();
  scene.add(model);

  const geometry = new THREE.BoxGeometry(0.98, 0.98, 0.98);
  const groups = new Map();

  const total = width * height * depth;

  if (blocks.length !== total) {
    throw new Error('Schematic block data has an unexpected size.');
  }

  for (let index = 0; index < blocks.length; index++) {
    const paletteIndex = Number(blocks[index]);

    if (!paletteIndex) continue;

    const blockName = palette[paletteIndex] || 'unknown';

    if (!groups.has(paletteIndex)) {
      groups.set(paletteIndex, {
        name: blockName,
        positions: []
      });
    }

    const x = index % width;
    const z = Math.floor(index / width) % depth;
    const y = Math.floor(index / (width * depth));

    groups.get(paletteIndex).positions.push({ x, y, z });
  }

  for (const [paletteIndex, group] of groups) {
    const positions = group.positions;
    const material = new THREE.MeshStandardMaterial({
      color: blockColour(group.name),
      roughness: 0.88,
      metalness: 0.02
    });

    const mesh = new THREE.InstancedMesh(
      geometry,
      material,
      positions.length
    );

    mesh.userData.positions = positions;
    mesh.userData.paletteIndex = paletteIndex;
    mesh.userData.blockName = group.name;

    const matrix = new THREE.Matrix4();

    positions.forEach((position, i) => {
      matrix.makeTranslation(
        position.x - width / 2,
        position.y,
        position.z - depth / 2
      );
      mesh.setMatrixAt(i, matrix);
    });

    mesh.instanceMatrix.needsUpdate = true;
    model.add(mesh);
  }

  model.userData.dimensions = { width, height, depth };

  const maxDimension = Math.max(width, height, depth);
  camera.position.set(
    maxDimension * 1.5,
    maxDimension * 1.15,
    maxDimension * 1.5
  );

  controls.target.set(0, height / 2, 0);
  controls.minDistance = Math.max(2, maxDimension * 0.15);
  controls.maxDistance = maxDimension * 6;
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
    const positions = mesh.userData.positions;

    positions.forEach((position, index) => {
      mesh.setColorAt(index, new THREE.Color(0xffffff));

      if (visibleLayer !== Infinity && position.y > visibleLayer) {
        mesh.setColorAt(index, new THREE.Color(0x252525));
      }
    });

    mesh.instanceColor.needsUpdate = true;

    mesh.visible = positions.some(position =>
      visibleLayer === Infinity || position.y <= visibleLayer
    );
  }
}

function updateModelPositions() {
  if (!model) return;

  const { height } = model.userData.dimensions;

  for (const mesh of model.children) {
    const positions = mesh.userData.positions;
    const matrix = new THREE.Matrix4();

    positions.forEach((position, index) => {
      const offset = exploded
        ? position.y * height * 0.035
        : 0;

      matrix.makeTranslation(
        position.x - model.userData.dimensions.width / 2,
        position.y + offset,
        position.z - model.userData.dimensions.depth / 2
      );

      mesh.setMatrixAt(index, matrix);
    });

    mesh.instanceMatrix.needsUpdate = true;
  }
}

function resetView() {
  if (!model || !camera || !controls) return;

  const { width, height, depth } = model.userData.dimensions;
  const maxDimension = Math.max(width, height, depth);

  camera.position.set(
    maxDimension * 1.5,
    maxDimension * 1.15,
    maxDimension * 1.5
  );

  controls.target.set(0, height / 2, 0);
  controls.update();

  autoRotate = true;
  exploded = false;
  visibleLayer = Infinity;

  const slider = document.getElementById('layerSlider');
  if (slider) slider.value = 0;

  document.getElementById('layerValue').textContent = 'All';
  document.getElementById('autoRotate').textContent = 'Pause rotation';
  document.getElementById('explodedView').classList.remove('active');

  updateModelPositions();
  updateLayerVisibility();
}

async function openSchematic(file, name) {
  activeRequest++;
  const requestId = activeRequest;

  current = {
    file,
    name: name || 'Wensstt schematic',
    bytes: null
  };

  title.textContent = current.name;
  meta.textContent = file;

  if (!dialog.open) dialog.showModal();

  makeControls();
  destroyScene();

  showStatus('Loading schematic block data…');

  try {
    const response = await fetch(
      `Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/schematics/${encodeURIComponent(file)}`
    );

    if (!response.ok) {
      throw new Error(`Schematic download failed (${response.status}).`);
    }

    current.bytes = new Uint8Array(await response.arrayBuffer());

    if (requestId !== activeRequest) return;

    const wasm = await loadWasm();

    if (requestId !== activeRequest) return;

    const json = wasm.inspect_litematic(current.bytes);
    const data = JSON.parse(json);

    if (requestId !== activeRequest) return;

    createScene();
    buildVoxelModel(data);

    meta.textContent =
      `${file} · ${data.blockCount.toLocaleString()} blocks · ${data.width} × ${data.height} × ${data.depth}`;

    clearStatus();
  } catch (error) {
    console.error('Wensstt 3D viewer error:', error);
    showStatus(`3D viewer error: ${error.message}`);
    meta.textContent = '3D model could not be loaded';
  }
}

window.addEventListener('wensstt:open-schematic', event => {
  const { file, title: schematicTitle } = event.detail || {};
  if (file) openSchematic(file, schematicTitle);
});

closeButton.addEventListener('click', () => dialog.close());

dialog.addEventListener('click', event => {
  if (event.target === dialog) dialog.close();
});

dialog.addEventListener('close', () => {
  activeRequest++;
  destroyScene();
  status.hidden = false;
  status.textContent = 'Choose a schematic and select VIEW 3D.';
});
