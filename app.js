
const farms = [
  {
    id:'nametag', name:'Wensstt Nametag Crafter', category:'Crafting', type:'CRAFTING FARM', image:'Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/farm-nametag.webp',
    description:'A high-throughput nametag crafting setup with a full and a mini schematic option.',
    stats:[['Output','650,000 nametags / hour'],['Storage','4 hours'],['Input','650,000 sugarcane + 72,000 iron / hour'],['Unit price','$100 / nametag'],['Calculated revenue','$65 million / hour']],
    versions:[
      {name:'Full build',file:'Wensstt_Nametag_v1.litematic',dimensions:'24 × 18 × 30',blocks:'5,652',palette:'115 block states',author:'wensstt108'},
      {name:'Mini build',file:'Wensstt_Nametag_Mini_v1.litematic',dimensions:'12 × 19 × 30',blocks:'3,400',palette:'109 block states',author:'wensstt108'}
    ], note:'The direct calculation checks out: 650,000 nametags/hour × $100 = $65m/hour. The separate “over $100m+ an hour” claim does not match those inputs and should not be used unless the output rate or sale price is different.'
  },
  {
    id:'mossy-v2',name:'Mossy Cobblestone Factory V2',category:'Resource Farms',type:'RESOURCE FACTORY',image:'Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/farm-mossy-v2.webp',
    description:'A multi-module mossy cobblestone production factory with several mod-count schematic sizes.',
    stats:[['100 Mod output','5.76 million mossy cobblestone / hour'],['100 Mod stated revenue','$77.28 million / hour'],['Daily stated revenue','$1.85 billion / day'],['Unverified cost figure','$430 per bone block (confirm what it applies to)']],
    versions:[
      {name:'100 Mod',file:'Wensstt_100_Mod_Mossy_Cobblestone_v2.1.litematic',dimensions:'60 × 37 × 69',blocks:'57,349',palette:'244 block states',author:'Wensstt'},
      {name:'60 Mod',file:'Wensstt_60_Mod_Mossy_Cobblestone_v2.1.litematic',dimensions:'52 × 38 × 47',blocks:'32,951',palette:'223 block states',author:'Wensstt'},
      {name:'40 Mod',file:'Wensstt_40_Mod_Mossy_Cobblestone_v2.1.litematic',dimensions:'30 × 38 × 70',blocks:'23,279',palette:'223 block states',author:'Wensstt'},
      {name:'20 Mod',file:'Wensstt_20_Mod_Mossy_Cobblestone_v2.1.litematic',dimensions:'28 × 40 × 32',blocks:'12,642',palette:'176 block states',author:'Wensstt'}
    ], faqs:[['Lava sources','Every lava on the cobble generators needs to be a source.'],['Filters','Set the first filter slot to moss blocks. Put single filter items in the other slots; use items that will not pass through the farm.'],['Crafter setup','Leave two slots directly above one another empty, then put one stack of moss and one stack of cobblestone into those slots.'],['Auto-sell','Do not enter and exit auto-sell too quickly.'],['Wall placement','On DonutSMP, place a wall next to the farm or cobblestone may be lost.'],['Water dispensers','Place one water bucket in each dispenser on top of the stone layer.']], note:'Output is corrected to mossy cobblestone: this is a mossy cobblestone factory, not a bone-block producer. The stated $77.28m/hour and $1.85b/day are consistent with each other ($77.28m × 24 = $1.85472b). However, that revenue implies about $13.42 per mossy cobblestone at 5.76m/hour. The supplied $430-per-bone-block figure does not clearly describe a mossy-cobblestone operating cost, so it is marked unverified and is not used to calculate the stated revenue.'
  },
  {
    id:'sugarcane',name:'Wensstt Sugarcane Bases',category:'Resource Farms',type:'RESOURCE FARM',image:'Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/farm-sugarcane.webp',
    description:'A large multi-level sugarcane base. The supplied performance figure is for the 40 Mod full-base schematic.',
    stats:[['Pure profit','$19.8 million / hour'],['Daily pure profit','$475.2 million / day'],['Version','40 Mod full base']],
    versions:[{name:'40 Mod full base',file:'Wenssttcane_40_mod_fullbase_v1.litematic',dimensions:'66 × 24 × 91',blocks:'108,500',author:'wensstt108'}],
    faqs:[['Before starting','Fill the towers completely with bonemeal before running. Refill from the top of the hopper line on the towers.'],['Starting the farm','Turn it on with the pressure plate, usually in the middle. Avoid stepping on and off too quickly.'],['Water dispensers','Place one water bucket in each dispenser on top of the stone layer.']], note:'The $19.8m/hour pure-profit figure implies $475.2m/day at 24-hour operation, so the daily figure checks out. The underlying sugarcane output, sale price and operating costs are not listed, so the profit itself cannot be independently recalculated.'
  },
  {
    id:'moss',name:'Wensstt Moss Farm',category:'Resource Farms',type:'RESOURCE FARM',image:'Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/farm-moss.webp',
    description:'A modular moss farm with 40, 60 and 100 Mod schematic versions.',
    stats:[['100 Mod output','3.2 million moss / hour'],['Sale price','$15 / moss'],['Calculated revenue','$48 million / hour'],['Calculated daily revenue','$1.152 billion / day'],['20 Mod listed build price','$600 million'],['40 Mod listed build price','$1.2 billion'],['60 Mod listed build price','$1.8 billion']],
    versions:[
      {name:'100 Mod',file:'Wensstt_100_Mod_Moss_v1.litematic',dimensions:'78 × 44 × 29',blocks:'31,898',author:'wensstt108'},
      {name:'60 Mod',file:'Wensstt_60_Mod_Moss_v1.litematic',dimensions:'50 × 45 × 29',blocks:'21,312',author:'wensstt108'},
      {name:'40 Mod',file:'Wensstt_40_Mod_Moss_v1.litematic',dimensions:'30 × 40 × 30',blocks:'12,989',author:'wensstt107'}
    ], note:'The production and revenue math checks out: 3.2m moss/hour × $15 = $48m/hour, and × 24 = $1.152b/day. The 20/40/60 Mod dollar figures are labelled as listed build prices, not production rates, because they do not scale as hourly output.'
  },
  {
    id:'berry',name:'Wensstt Berry Farm',category:'Resource Farms',type:'RESOURCE FARM',image:'Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/farm-berry.webp',
    description:'A 6 Mod sweet-berry farm with high-volume storage and several supplied BB-price profit scenarios.',
    stats:[['Output','5 million sweet berries / hour'],['Revenue','$120 million / hour'],['Per-mod output','833,000 berries / hour'],['Per-mod revenue','$19.6 million / hour'],['Per-mod profit','About $10 million / hour at $325 BB'],['Storage','2.5 million bone blocks'],['Stated storage duration','13.5 hours']],
    versions:[{name:'6 Mod full base',file:'Wensstt_Berry_6_mod_fullbase_v1.litematic',dimensions:'42 × 22 × 13',blocks:'5,309',author:'wensstt108'}],
    scenarios:[['$550 BB','$18.4 million / hour'],['$500 BB','$27.6 million / hour'],['$450 BB','$36.9 million / hour']],
    faqs:[['Fox chambers','Each chamber on top of the farm must be filled with four foxes.'],['Storage','Storage is not included in the module; storage is for full bases.']], note:'The 5m berries/hour and $120m/hour imply a sale price of $24 per berry. The stated per-Mod revenue of $19.6m × 6 = $117.6m/hour, so it does not exactly match the $120m total (likely rounding or different pricing). The listed BB-price profit scenarios are preserved as supplied. Storage capacity and 13.5-hour duration need an operating-rate check before being treated as verified.'
  },
  {
    id:'snow',name:'Lossless Snow Loader',category:'Utility',type:'UTILITY / LOADER',image:'Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/farm-snow.webp',
    description:'A compact snow-loader mechanism designed to minimise shulker loss.',
    stats:[['Reported loss','About 1 shulker in 300'],['Approx. success rate','99.67%']],
    versions:[{name:'Standard',file:'Martins_Snow_Loader.litematic',dimensions:'3 × 4 × 4',blocks:'41',author:'_75m'},{name:'Explained version',file:'Martins_Snow_Loader_explained_.litematic',dimensions:'3 × 4 × 4',blocks:'44',author:'_75m'}],
    note:'“Lossless” is the design name; the reported performance is approximately one lost shulker per 300. That corresponds to about 99.67% successful transfers, so the label is not a zero-loss guarantee.'
  },
  {
    id:'bbc-ultimate',name:'Wensstt BBC — Ultimate',category:'Crafting',type:'BONE BLOCK CRAFTER',image:'Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/farm-bbc-ultimate.webp',
    description:'The large Bone Block Crafter array, designed around a substantial bone supply and storage buffer.',
    stats:[['Crafters','2,100'],['Bone input','1.5+ pages / second'],['Storage','14 million bone blocks'],['Equivalent bone storage','42 million bones'],['Daily bone requirement','600 million bones'],['Stated profit','$6 billion / day']],
    versions:[{name:'Ultimate fixed',file:'Wensstt_BBC_Ultimate_v1_fixed.litematic',dimensions:'Not yet verified',blocks:'Not yet verified',author:'Not yet verified'}],
    faqs:[['Crafter facing and slots','Leave the crafters facing into the water empty. Set the other crafters to one slot.'],['Recipe and materials','Fill the shulker-crafter with the recipe, then fill the chests with the required materials.'],['Loaders','Only change blocks on the loaders if you know what you are doing.'],['Dye or bonemeal output','If it crafts dye or bonemeal, the crafters were not set correctly. The supplied instructions state that dye crafting is impossible when everything is configured correctly.']], note:'The schematic file is included. Dimensions, block count and author are not shown until verified from the file metadata. The 14m bone-block storage equals 42m bones at 3 bones per block. At 600m bones/day, $6b/day implies $10 net profit per bone. The 42m-bone storage buffer would hold about 1.68 hours of that stated daily input. These figures are retained as supplied but need actual throughput and current server prices to verify.'
  },
  {
    id:'bbc-mini',name:'Wensstt BBC — Mini',category:'Crafting',type:'BONE BLOCK CRAFTER',image:'Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/farm-bbc-mini.webp',
    description:'A smaller Bone Block Crafter design with 400 crafters.',
    stats:[['Crafters','400'],['Output','1.7 million bone blocks / hour']],
    versions:[{name:'Mini v1.1',file:'Wensstt_BBC_mini_v1.1.litematic',dimensions:'16 × 19 × 24',blocks:'4,033',author:'_75m'}],
    note:'The 1.7m bone blocks/hour figure is user-supplied. No revenue or input-cost claim is made, so profitability cannot be checked from the current information.'
  },
  {
    id:'mossy-crafter',name:'Wensstt Mossy Cobblestone Crafter',category:'Crafting',type:'CRAFTING FARM',image:'Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/farm-mossy-crafter.webp',
    description:'A 20, 40, 60 and 100 Mod set of mossy cobblestone crafting builds.',
    stats:[['100 Mod output','55.2 million mossy cobblestone / hour'],['Daily output','1.3248 billion / day'],['20 Mod listed build price','$900 million'],['40 Mod listed build price','$1.8 billion'],['60 Mod listed build price','$2.7 billion']],
    versions:[
      {name:'100 Mod',file:'Wensstt_100_mod_Mossy_Cobblestone_v1.litematic',dimensions:'Not yet verified',blocks:'Not yet verified'},
      {name:'60 Mod',file:'Wensstt_60_mod_Mossy_Cobblestone_v1.litematic',dimensions:'Not yet verified',blocks:'Not yet verified'},
      {name:'40 Mod',file:'Wensstt_40_mod_Mossy_Cobblestone_v1.litematic',dimensions:'Not yet verified',blocks:'Not yet verified'},
      {name:'20 Mod',file:'Wensstt_20_Mod_Mossy_Cobblestone_v1.1.litematic',dimensions:'Not yet verified',blocks:'Not yet verified'}
    ], faqs:[['Lava sources','Every lava on the cobble generators needs to be a source.'],['Filters','Set the first filter slot to moss blocks. Put single filter items in the other slots; use items that will not pass through the farm.'],['Crafter setup','Leave two slots directly above one another empty, then put one stack of moss and one stack of cobblestone into those slots.'],['Comparator clocks (V1)','Turn on every comparator clock. The supplied note recommends doing this while building so none are missed.'],['Water dispensers','Place one water bucket in each dispenser on top of the stone layer.']], note:'The 100 Mod output of 55.2m mossy cobblestone/hour gives exactly 1.3248b/day. The 20/40/60 Mod figures are shown as listed build prices rather than production rates. Schematic metadata has not yet been verified.'
  },
  {
    id:'bamboo',name:'Wensstt Bamboo Farm',category:'Resource Farms',type:'RESOURCE FARM',image:'Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/farm-bamboo.webp',
    description:'A compact bamboo farm family, with 1, 4 and 8 Mod schematic options.',
    stats:[['Pure profit','About $1 million / hour per 8 Mod'],['Recommended balance','$50 million–$500 million']],
    versions:[
      {name:'8 Mod',file:'Wensstt_8_mod_bamboo.litematic',dimensions:'62 × 7 × 73',blocks:'19,127',author:'wensstt107'},
      {name:'4 Mod',file:'Wensstt_4_mod_bamboo.litematic',dimensions:'62 × 7 × 37',blocks:'9,706',author:'wensstt107'},
      {name:'1 Mod',file:'Wensstt_1_mod_bamboo.litematic',dimensions:'62 × 7 × 10',blocks:'2,641',author:'wensstt107'}
    ], note:'The approximate $1m/hour profit applies to the 8 Mod version only. The 1/4 Mod versions are listed as schematics, but no scaled profit figures are claimed. The recommended balance is user-supplied.'
  }
];

const grid = document.getElementById('farmGrid');
const search = document.getElementById('farmSearch');
let filter = 'All';

const money = n => '$' + Math.round(n).toLocaleString('en-US');

function esc(s) {
  return String(s ?? '').replace(/[&<>"']/g, c => ({
    '&':'&amp;',
    '<':'&lt;',
    '>':'&gt;',
    '"':'&quot;',
    "'":'&#39;'
  }[c]));
}

// --------------------------------------------------
// FARM PROFIT CALCULATOR STORAGE
// --------------------------------------------------

const CALCULATOR_STORAGE_KEY = 'wensstt-farm-profit-v1';

function loadFarmMaterials(farmId) {
  try {
    const all = JSON.parse(
      localStorage.getItem(CALCULATOR_STORAGE_KEY) || '{}'
    );

    return Array.isArray(all[farmId]) ? all[farmId] : [
      { id: crypto.randomUUID(), name: '', type: 'input', quantity: 0, price: 0 },
      { id: crypto.randomUUID(), name: '', type: 'output', quantity: 0, price: 0 }
    ];
  } catch {
    return [];
  }
}

function saveFarmMaterials(farmId, rows) {
  try {
    const all = JSON.parse(
      localStorage.getItem(CALCULATOR_STORAGE_KEY) || '{}'
    );

    all[farmId] = rows;
    localStorage.setItem(CALCULATOR_STORAGE_KEY, JSON.stringify(all));
  } catch (error) {
    console.warn('Could not save farm calculator:', error);
  }
}

function calculatorMarkup(farmId) {
  const rows = loadFarmMaterials(farmId);

  return `
    <section class="farm-detail-section farm-profit-section">
      <div class="profit-heading">
        <div>
          <span class="profit-kicker">WENSSTT LIVE TOOL</span>
          <h3>Farm Profit Calculator</h3>
          <p class="section-hint">
            Add every material your farm buys and sells. Quantities and prices are calculated per hour.
          </p>
        </div>
        <span class="profit-live-label">LIVE CALCULATION</span>
      </div>

      <div class="profit-table-wrap">
        <div class="profit-table-head">
          <span>ITEM / MATERIAL</span>
          <span>TYPE</span>
          <span>QTY / HOUR</span>
          <span>PRICE / ITEM</span>
          <span>TOTAL / HOUR</span>
          <span></span>
        </div>

        <div class="profit-rows" data-farm-calculator="${esc(farmId)}">
          ${rows.map(materialRowMarkup).join('')}
        </div>
      </div>

      <button type="button" class="profit-add-button" data-add-material="${esc(farmId)}">
        + ADD MATERIAL
      </button>

      <div class="profit-results" id="profitResults-${esc(farmId)}">
        <div class="profit-result-card">
          <small>HOURLY REVENUE</small>
          <strong class="profit-revenue">$0</strong>
        </div>
        <div class="profit-result-card">
          <small>HOURLY MATERIAL COST</small>
          <strong class="profit-cost">$0</strong>
        </div>
        <div class="profit-result-card profit-net-card">
          <small>NET PROFIT / HOUR</small>
          <strong class="profit-net">$0</strong>
          <span class="profit-status">Add your materials to calculate.</span>
        </div>
        <div class="profit-result-card">
          <small>NET PROFIT / DAY</small>
          <strong class="profit-daily">$0</strong>
          <span>Based on 24 hours of operation.</span>
        </div>
      </div>

      <p class="profit-footnote">
        Input = you buy the item. Output = you sell the item.
        Prices are editable and saved separately for this farm in this browser.
      </p>
    </section>
  `;
}

function materialRowMarkup(row) {
  return `
    <div class="profit-row" data-material-id="${esc(row.id)}">
      <input
        class="profit-name"
        type="text"
        placeholder="e.g. Bone block"
        aria-label="Material name"
        value="${esc(row.name)}"
      >

      <select class="profit-type" aria-label="Material type">
        <option value="input" ${row.type === 'input' ? 'selected' : ''}>Input · Buy</option>
        <option value="output" ${row.type === 'output' ? 'selected' : ''}>Output · Sell</option>
      </select>

      <input
        class="profit-quantity"
        type="number"
        min="0"
        step="any"
        placeholder="0"
        aria-label="Quantity per hour"
        value="${Number(row.quantity) || 0}"
      >

      <input
        class="profit-price"
        type="number"
        min="0"
        step="any"
        placeholder="0"
        aria-label="Price per item"
        value="${Number(row.price) || 0}"
      >

      <strong class="profit-line-total">$0</strong>

      <button
        type="button"
        class="profit-remove"
        aria-label="Remove material"
        title="Remove material"
      >×</button>
    </div>
  `;
}

function getCalculatorRows(container) {
  return [...container.querySelectorAll('.profit-row')].map(row => ({
    id: row.dataset.materialId,
    name: row.querySelector('.profit-name').value,
    type: row.querySelector('.profit-type').value,
    quantity: Math.max(0, Number(row.querySelector('.profit-quantity').value) || 0),
    price: Math.max(0, Number(row.querySelector('.profit-price').value) || 0)
  }));
}

function calculateFarmProfit(farmId) {
  const container = document.querySelector(
    `[data-farm-calculator="${CSS.escape(farmId)}"]`
  );

  const results = document.getElementById(`profitResults-${farmId}`);

  if (!container || !results) return;

  const rows = getCalculatorRows(container);

  let revenue = 0;
  let costs = 0;

  container.querySelectorAll('.profit-row').forEach(row => {
    const quantity = Math.max(
      0,
      Number(row.querySelector('.profit-quantity').value) || 0
    );

    const price = Math.max(
      0,
      Number(row.querySelector('.profit-price').value) || 0
    );

    const type = row.querySelector('.profit-type').value;
    const total = quantity * price;

    row.querySelector('.profit-line-total').textContent = money(total);

    if (type === 'output') {
      revenue += total;
    } else {
      costs += total;
    }
  });

  const profit = revenue - costs;

  results.querySelector('.profit-revenue').textContent = money(revenue);
  results.querySelector('.profit-cost').textContent = money(costs);

  const netElement = results.querySelector('.profit-net');
  const netCard = results.querySelector('.profit-net-card');
  const status = results.querySelector('.profit-status');

  netElement.textContent =
    (profit > 0 ? '+' : '') + money(profit);

  netCard.classList.toggle('is-profit', profit > 0);
  netCard.classList.toggle('is-loss', profit < 0);

  if (profit > 0) {
    status.textContent = 'Your farm is profitable.';
  } else if (profit < 0) {
    status.textContent = 'Your farm is operating at a loss.';
  } else {
    status.textContent = 'Break-even or waiting for materials.';
  }

  results.querySelector('.profit-daily').textContent =
    money(profit * 24);

  saveFarmMaterials(farmId, rows);
}

// --------------------------------------------------
// FARM LIBRARY
// --------------------------------------------------

function render() {
  const q = search.value.trim().toLowerCase();

  const list = farms.filter(f =>
    (filter === 'All' || f.category === filter) &&
    [
      f.name,
      f.description,
      f.type,
      f.stats.map(x => x.join(' ')).join(' ')
    ].join(' ').toLowerCase().includes(q)
  );

  grid.innerHTML = list.length
    ? list.map(f => `
      <article
        class="build-card farm-card"
        tabindex="0"
        role="button"
        data-id="${esc(f.id)}"
        aria-label="Open ${esc(f.name)} details"
      >
        <div class="build-art farm-art">
          <img src="${f.image}" alt="${esc(f.name)} schematic preview" loading="lazy">
          <span class="farm-index">W / FARM ${String(farms.indexOf(f) + 1).padStart(2, '0')}</span>
          <span class="farm-version-count">
            ${f.versions.length} ${f.versions.length === 1 ? 'SCHEMATIC' : 'VERSIONS'}
          </span>
        </div>

        <div class="build-info">
          <div class="build-meta">
            <span>${esc(f.type)}</span>
            <span>${esc(f.category)}</span>
          </div>

          <h3>${esc(f.name)}</h3>
          <p>${esc(f.description)}</p>

          <div class="build-bottom">
            <span>${f.versions.length} downloadable ${f.versions.length === 1 ? 'schematic' : 'schematics'}</span>
            <b>VIEW FARM ↗</b>
          </div>
        </div>
      </article>
    `).join('')
    : '<div class="empty-state">No farms match that search. Try another name or category.</div>';

  document.getElementById('resultCount').textContent =
    `SHOWING ${list.length} OF ${farms.length} WENSSTT FARMS & BUILDS`;
}

document.querySelectorAll('.filters button').forEach(button => {
  button.addEventListener('click', () => {
    document.querySelectorAll('.filters button').forEach(item =>
      item.classList.remove('active')
    );

    button.classList.add('active');
    filter = button.dataset.filter;
    render();
  });
});

search.addEventListener('input', render);

// --------------------------------------------------
// OPEN FARM DETAILS
// --------------------------------------------------

function openFarm(id) {
  const f = farms.find(x => x.id === id);
  if (!f) return;

  const stats = f.stats.map(([key, value]) => `
    <div class="farm-stat">
      <small>${esc(key)}</small>
      <strong>${esc(value)}</strong>
    </div>
  `).join('');

  const versions = f.versions.map(v => `
    <article class="schematic-row">
      <div class="schematic-copy">
        <b>${esc(v.name)}</b>
        <small>
          ${esc(v.dimensions || 'Dimensions not verified')} ·
          ${esc(v.blocks || 'Block count not verified')} blocks
          ${v.author ? ' · by ' + esc(v.author) : ''}
        </small>
        ${v.palette ? `<small>${esc(v.palette)}</small>` : ''}
      </div>

      <div class="schematic-actions">
        <button
          class="view-schematic-btn"
          data-schematic="${esc(v.file)}"
          data-title="${esc(f.name + ' · ' + v.name)}"
        >VIEW 3D ↗</button>

        <a
          class="download-link"
href="Wensstt-Rust-WASM-Upload-Package/wensstt-website/assets/schematics/${encodeURIComponent(v.file)}"
          download
        >DOWNLOAD ↓</a>
      </div>
    </article>
  `).join('');

  const scenarios = f.scenarios
    ? `
      <section class="farm-detail-section">
        <h3>Profit scenarios</h3>
        <div class="scenario-grid">
          ${f.scenarios.map(([a, b]) => `
            <div>
              <small>${esc(a)}</small>
              <b>${esc(b)}</b>
            </div>
          `).join('')}
        </div>
      </section>
    `
    : '';

  const faqs = f.faqs
    ? `
      <section class="farm-detail-section">
        <h3>Build FAQ & setup notes</h3>
        <div class="farm-faq-list">
          ${f.faqs.map(([q, a]) => `
            <details>
              <summary>${esc(q)}</summary>
              <p>${esc(a)}</p>
            </details>
          `).join('')}
        </div>
      </section>
    `
    : '';

  document.getElementById('dialogContent').innerHTML = `
    <div class="farm-dialog-layout">
      <div class="farm-dialog-image">
        <img src="${f.image}" alt="${esc(f.name)}">
      </div>

      <div class="farm-dialog-content">
        <div class="eyebrow green">
          WENSSTT BUILD LIBRARY / ${esc(f.type)}
        </div>

        <h2>${esc(f.name)}</h2>
        <p class="farm-lede">${esc(f.description)}</p>

        <section class="farm-detail-section">
          <h3>Performance & specifications</h3>
          <div class="farm-stats">${stats}</div>
        </section>

        ${calculatorMarkup(f.id)}
        ${scenarios}
        ${faqs}

        <section class="farm-detail-section">
          <h3>Download schematics</h3>
          <p class="section-hint">
            Choose the version you want to build. Files are supplied in Litematica format.
          </p>
          <div class="schematic-list">${versions}</div>
        </section>

        <p class="farm-note">
          <b>Build notes:</b>
          ${esc(f.note || 'Specs supplied by the Wensstt build team.')}
        </p>

        <a
          class="btn green-btn"
          href="https://discord.gg/wensstt"
          target="_blank"
          rel="noreferrer"
        >ASK THE WENSSTT CREW ↗</a>
      </div>
    </div>
  `;

  document.getElementById('farmDialog').showModal();

  calculateFarmProfit(f.id);
}

// --------------------------------------------------
// CALCULATOR INTERACTIONS
// --------------------------------------------------

document.getElementById('dialogContent').addEventListener('input', event => {
  const container = event.target.closest('[data-farm-calculator]');
  if (!container) return;

  calculateFarmProfit(container.dataset.farmCalculator);
});

document.getElementById('dialogContent').addEventListener('change', event => {
  const container = event.target.closest('[data-farm-calculator]');
  if (!container) return;

  calculateFarmProfit(container.dataset.farmCalculator);
});

document.getElementById('dialogContent').addEventListener('click', event => {
  const addButton = event.target.closest('[data-add-material]');

  if (addButton) {
    const farmId = addButton.dataset.addMaterial;

    const container = document.querySelector(
      `[data-farm-calculator="${CSS.escape(farmId)}"]`
    );

    if (!container) return;

    const row = {
      id: crypto.randomUUID(),
      name: '',
      type: 'input',
      quantity: 0,
      price: 0
    };

    container.insertAdjacentHTML(
      'beforeend',
      materialRowMarkup(row)
    );

    calculateFarmProfit(farmId);
    container.querySelector('.profit-row:last-child .profit-name')?.focus();
    return;
  }

  const removeButton = event.target.closest('.profit-remove');

  if (removeButton) {
    const container = removeButton.closest('[data-farm-calculator]');
    const farmId = container.dataset.farmCalculator;

    removeButton.closest('.profit-row').remove();

    calculateFarmProfit(farmId);
    return;
  }

  const schematicButton = event.target.closest('.view-schematic-btn');

  if (schematicButton) {
    window.dispatchEvent(new CustomEvent('wensstt:open-schematic', {
      detail: {
        file: schematicButton.dataset.schematic,
        title: schematicButton.dataset.title
      }
    }));
  }
});

// --------------------------------------------------
// FARM CARD EVENTS
// --------------------------------------------------

grid.addEventListener('click', event => {
  const card = event.target.closest('.build-card');
  if (card) openFarm(card.dataset.id);
});

grid.addEventListener('keydown', event => {
  if (
    (event.key === 'Enter' || event.key === ' ') &&
    event.target.classList.contains('build-card')
  ) {
    event.preventDefault();
    openFarm(event.target.dataset.id);
  }
});

document.getElementById('closeDialog').onclick = () =>
  document.getElementById('farmDialog').close();

document.getElementById('farmDialog').addEventListener('click', event => {
  if (event.target.id === 'farmDialog') {
    event.currentTarget.close();
  }
});

// --------------------------------------------------
// SPAWNER CALCULATOR — WENSSTT SKELETON PILE FORMULA
// --------------------------------------------------

const SKELETON_PILE_LIMIT = 1505.35;
function bonesPerMinuteForPile(spawners) {
  const n = Math.max(0, Number(spawners) || 0);
  // Exact production curve supplied by Wensstt. Keep these coefficients unchanged.
  return Math.max(0, 1505.35 - 0.39567 * Math.exp(8.24358 - 0.00134606 * n));
}

function spawner() {
  const spawnersPerPile = Math.max(0, Math.floor(Number(document.getElementById('spawnerCount').value) || 0));
  const pileCount = Math.max(0, Math.floor(Number(document.getElementById('pileCount').value) || 0));
  const pricePerBone = Math.max(0, Number(document.getElementById('itemPrice').value) || 0);
  const perPile = bonesPerMinuteForPile(spawnersPerPile);
  const totalBonesPerMinute = perPile * pileCount;
  const hourlyRevenue = totalBonesPerMinute * 60 * pricePerBone;

  document.getElementById('perPileOutput').textContent = Math.round(perPile).toLocaleString() + ' bones / min';
  document.getElementById('totalPileOutput').textContent = Math.round(totalBonesPerMinute).toLocaleString() + ' bones / min total';
  document.getElementById('hourlyRevenue').textContent = money(hourlyRevenue) + ' / hour';
  document.getElementById('dailyRevenue').textContent = money(hourlyRevenue * 24);

  const graphMax = 10000;
  const curve = [];
  for (let i = 0; i <= 100; i++) {
    const count = graphMax * i / 100;
    const output = bonesPerMinuteForPile(count);
    const x = 75 + count / graphMax * 775;
    const y = 315 - output / SKELETON_PILE_LIMIT * 270;
    curve.push((i ? 'L' : 'M') + x.toFixed(2) + ' ' + y.toFixed(2));
  }
  const path = curve.join(' ');
  document.getElementById('spawnerGraphLine').setAttribute('d', path);
  document.getElementById('spawnerGraphArea').setAttribute('d', path + ' L850 315 L75 315Z');

  const graphX = Math.min(graphMax, spawnersPerPile);
  const graphY = perPile;
  const graphPoint = document.getElementById('spawnerGraphPoint');
  const graphLabel = document.getElementById('spawnerGraphAnnotation');
  graphPoint.setAttribute('cx', (75 + graphX / graphMax * 775).toFixed(1));
  graphPoint.setAttribute('cy', (315 - graphY / SKELETON_PILE_LIMIT * 270).toFixed(1));
  graphLabel.setAttribute('x', Math.min(670, 90 + graphX / graphMax * 775).toFixed(1));
  graphLabel.setAttribute('y', Math.max(65, 300 - graphY / SKELETON_PILE_LIMIT * 270).toFixed(1));
  graphLabel.textContent = spawnersPerPile.toLocaleString() + ' spawners / pile · ' + Math.round(perPile).toLocaleString() + ' bones/min';

  document.getElementById('spawnerPileSummary').textContent =
    pileCount.toLocaleString() + ' pile' + (pileCount === 1 ? '' : 's') +
    ' · ' + Math.round(totalBonesPerMinute).toLocaleString() + ' bones/min total';
}

['spawnerCount', 'pileCount', 'itemPrice'].forEach(id => {
  document.getElementById(id).addEventListener('input', spawner);
});
spawner();

// --------------------------------------------------
// MOBILE NAVIGATION
// --------------------------------------------------

const menu = document.querySelector('.menu');
const nav = document.querySelector('.header nav');

menu.addEventListener('click', () =>
  nav.classList.toggle('open')
);

nav.querySelectorAll('a').forEach(link => {
  link.addEventListener('click', () =>
    nav.classList.remove('open')
  );
});

render();
window.WENSSTT_FARMS = farms;


// WENSSTT ARCADE: IQ TEST + REDSTONE RHYTHM
(() => {
  // IQ test: single, predictable state machine for answer -> feedback -> next.
  const iqStart = document.getElementById('iqStart');
  const iqStatus = document.getElementById('iqStatus');
  const iqQuestion = document.getElementById('iqQuestion');
  const iqAnswers = document.getElementById('iqAnswers');
  const iqFeedback = document.getElementById('iqFeedback');
  const iqResult = document.getElementById('iqResult');
  if (iqStart && iqStatus && iqQuestion && iqAnswers && iqFeedback && iqResult) {
    const questions = [
      { q:'What number comes next? 2, 4, 8, 16, …', a:['18','24','32','36'], correct:2, why:'The sequence doubles each time: 2 × 2 = 4, 4 × 2 = 8, and 8 × 2 = 16. So the next number is 16 × 2 = 32.' },
      { q:'Which one does not belong?', a:['Copper','Iron','Gold','Oak'], correct:3, why:'Copper, iron and gold are metals. Oak is a type of wood, so it belongs to a different category.' },
      { q:'If 3 machines make 3 items in 3 minutes, how long do 6 machines take to make 6 items at the same rate?', a:['3 minutes','6 minutes','9 minutes','18 minutes'], correct:0, why:'Each machine makes one item in 3 minutes. With 6 machines working at the same time, they make 6 items in those same 3 minutes.' },
      { q:'Find the missing number: 1, 1, 2, 3, 5, 8, …', a:['10','11','13','16'], correct:2, why:'Each number is the sum of the two numbers before it. The last two are 5 and 8, and 5 + 8 = 13.' },
      { q:'A redstone torch is powering a block. What happens to that power when the torch turns off, assuming no other source powers the block?', a:['The block stays powered forever','The block loses that power','The block becomes water','Nothing can change'], correct:1, why:'The torch was the only power source. When it turns off, it stops powering the block, so the block loses that power.' }
    ];
    let iqIndex = 0, iqScore = 0, iqAnswered = false, iqRunning = false;

    function renderIqQuestion() {
      const item = questions[iqIndex];
      iqAnswered = false;
      iqStatus.textContent = 'QUESTION ' + (iqIndex + 1) + ' / ' + questions.length + ' · SCORE ' + iqScore;
      iqQuestion.hidden = false;
      iqQuestion.textContent = item.q;
      iqAnswers.hidden = false;
      iqAnswers.replaceChildren();
      iqFeedback.hidden = true;
      iqFeedback.className = 'iq-feedback';
      iqFeedback.textContent = '';
      iqResult.hidden = true;
      item.a.forEach((answer,index) => {
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'iq-answer';
        button.textContent = answer;
        button.addEventListener('click', () => {
          if (iqAnswered) return;
          iqAnswered = true;
          const correct = index === item.correct;
          if (correct) iqScore++;
          [...iqAnswers.children].forEach((choice,i) => {
            choice.disabled = true;
            if (i === item.correct) choice.classList.add('is-correct');
            if (i === index && !correct) choice.classList.add('is-incorrect');
          });
          iqStatus.textContent = correct ? '✓ CORRECT · SCORE ' + iqScore : '✕ NOT QUITE · SCORE ' + iqScore;
          iqFeedback.hidden = false;
          iqFeedback.className = 'iq-feedback ' + (correct ? 'feedback-correct' : 'feedback-incorrect');
          const heading = document.createElement('strong');
          heading.textContent = correct ? 'Correct answer!' : 'Not quite — here’s why:';
          const explanation = document.createElement('p');
          explanation.textContent = item.why;
          iqFeedback.replaceChildren(heading, explanation);
          iqStart.textContent = iqIndex === questions.length - 1 ? 'VIEW FINAL SCORE ↗' : 'NEXT QUESTION ↗';
          iqStart.hidden = false;
        });
        iqAnswers.appendChild(button);
      });
      iqStart.textContent = 'CHOOSE AN ANSWER';
      iqStart.hidden = true;
    }

    function finishIq() {
      iqRunning = false;
      iqQuestion.hidden = true;
      iqAnswers.hidden = true;
      iqFeedback.hidden = true;
      iqResult.hidden = false;
      const rating = iqScore === 5 ? 'Perfect run — redstone mastermind!' : iqScore >= 3 ? 'Nice work — sharp thinking!' : 'Keep practising — you’ll get even sharper.';
      iqResult.textContent = 'You scored ' + iqScore + ' / ' + questions.length + '. ' + rating;
      iqStatus.textContent = 'CHALLENGE COMPLETE';
      iqStart.textContent = 'PLAY AGAIN ↗';
      iqStart.hidden = false;
    }

    function startIq() {
      iqIndex = 0;
      iqScore = 0;
      iqRunning = true;
      renderIqQuestion();
    }

    iqStart.addEventListener('click', () => {
      if (!iqRunning) {
        startIq();
        return;
      }
      if (!iqAnswered) return;
      if (iqIndex < questions.length - 1) {
        iqIndex++;
        renderIqQuestion();
      } else {
        finishIq();
      }
    });
  }

  // Redstone Rhythm: watch a growing four-lamp signal and repeat it.
  const rhythmStart = document.getElementById('rhythmStart');
  const rhythmStatus = document.getElementById('rhythmStatus');
  const rhythmLevel = document.getElementById('rhythmLevel');
  const rhythmBest = document.getElementById('rhythmBest');
  const pads = [...document.querySelectorAll('.rhythm-pad')];
  if (rhythmStart && rhythmStatus && pads.length === 4) {
    let sequence = [], playerStep = 0, accepting = false, round = 0, best = 0, playbackToken = 0;
    try { best = Number(localStorage.getItem('wenssttRhythmBest')) || 0; } catch (_) {}
    if (rhythmBest) rhythmBest.textContent = 'BEST ' + best;
    const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
    async function flashPad(index, duration=330) {
      const pad = pads[index];
      pad.classList.add('lit');
      await sleep(duration);
      pad.classList.remove('lit');
      await sleep(130);
    }
    async function playSequence() {
      accepting = false;
      const token = ++playbackToken;
      rhythmStatus.textContent = 'WATCH THE SIGNAL…';
      pads.forEach(pad => pad.disabled = true);
      for (const index of sequence) {
        if (token !== playbackToken) return;
        await flashPad(index, Math.max(190,340 - round * 8));
      }
      if (token !== playbackToken) return;
      accepting = true;
      playerStep = 0;
      pads.forEach(pad => pad.disabled = false);
      rhythmStatus.textContent = 'YOUR TURN — REPEAT THE PATTERN';
    }
    function nextRound() {
      round++;
      sequence.push(Math.floor(Math.random() * 4));
      if (rhythmLevel) rhythmLevel.textContent = 'LEVEL ' + round;
      playSequence();
    }
    function endGame() {
      accepting = false;
      playbackToken++;
      pads.forEach(pad => { pad.disabled = true; pad.classList.remove('lit'); });
      if (round > best) {
        best = round;
        try { localStorage.setItem('wenssttRhythmBest', String(best)); } catch (_) {}
      }
      if (rhythmBest) rhythmBest.textContent = 'BEST ' + best;
      rhythmStatus.textContent = 'SIGNAL LOST — YOU REACHED LEVEL ' + round + '.';
      rhythmStart.textContent = 'TRY AGAIN ↗';
      rhythmStart.hidden = false;
    }
    pads.forEach((pad,index) => {
      pad.disabled = true;
      pad.addEventListener('click', async () => {
        if (!accepting) return;
        accepting = false;
        await flashPad(index,180);
        if (index !== sequence[playerStep]) {
          endGame();
          return;
        }
        playerStep++;
        if (playerStep === sequence.length) {
          rhythmStatus.textContent = 'CLEAN SIGNAL! NEXT LEVEL…';
          setTimeout(nextRound,550);
        } else {
          accepting = true;
        }
      });
    });
    rhythmStart.addEventListener('click', () => {
      playbackToken++;
      sequence = []; round = 0; playerStep = 0; accepting = false;
      pads.forEach(pad => { pad.disabled = true; pad.classList.remove('lit'); });
      rhythmStart.hidden = true;
      nextRound();
    });
  }
})();


// WENSSTT ARCADE NAVIGATION: game picker and individual game screens
(() => {
  const picker = document.getElementById('gamesPicker');
  const grid = document.getElementById('gamesGrid');
  if (!picker || !grid) return;
  const panels = [...grid.querySelectorAll('[data-game-panel]')];

  function showGame(name) {
    const selected = panels.find(panel => panel.dataset.gamePanel === name);
    if (!selected) return;
    picker.hidden = true;
    grid.hidden = false;
    grid.classList.add('game-open');
    panels.forEach(panel => { panel.hidden = panel !== selected; });
    selected.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }

  function showPicker() {
    panels.forEach(panel => { panel.hidden = true; });
    grid.classList.remove('game-open');
    grid.hidden = true;
    picker.hidden = false;
    picker.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }

  picker.addEventListener('click', event => {
    const choice = event.target.closest('[data-open-game]');
    if (choice) showGame(choice.dataset.openGame);
  });

  grid.addEventListener('click', event => {
    if (event.target.closest('[data-games-back]')) showPicker();
  });
})();
