(() => {
  'use strict';

  const $ = id => document.getElementById(id);
  const list = $('plannerFarmList');
  if (!list) return;

  const STORAGE_KEY = 'wensstt-farm-planner-v1';
  const balanceInput = $('plannerBalance');
  const maxInput = $('plannerMaxPurchases');
  const horizonInput = $('plannerHorizon');
  const summary = $('plannerSummary');
  const stats = $('plannerStats');
  const order = $('plannerOrder');
  const chart = $('plannerChart');

  const parseMoney = value => {
    const raw = String(value ?? '').trim().toLowerCase().replace(/[, $]/g, '');
    if (!raw) return NaN;
    const match = raw.match(/^([0-9]*\\.?[0-9]+)([kmbt]?)$/);
    if (!match) return NaN;
    const multiplier = { '': 1, k: 1e3, m: 1e6, b: 1e9, t: 1e12 }[match[2]];
    return Number(match[1]) * multiplier;
  };

  const formatMoney = value => {
    if (!Number.isFinite(value)) return '—';
    const abs = Math.abs(value);
    if (abs >= 1e12) return '$' + (value / 1e12).toFixed(2).replace(/\\.?0+$/, '') + 'T';
    if (abs >= 1e9) return '$' + (value / 1e9).toFixed(2).replace(/\\.?0+$/, '') + 'B';
    if (abs >= 1e6) return '$' + (value / 1e6).toFixed(2).replace(/\\.?0+$/, '') + 'M';
    if (abs >= 1e3) return '$' + (value / 1e3).toFixed(2).replace(/\\.?0+$/, '') + 'K';
    return '$' + Math.round(value).toLocaleString('en-US');
  };

  const escapeHTML = value => String(value).replace(/[&<>"']/g, char => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
  })[char]);

  function rows() {
    return [...list.querySelectorAll('.planner-farm-row')].map(row => ({
      name: row.querySelector('[data-planner-name]').value.trim(),
      cost: parseMoney(row.querySelector('[data-planner-cost]').value),
      income: parseMoney(row.querySelector('[data-planner-income]').value)
    }));
  }

  function save() {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify({
        balance: balanceInput.value,
        max: maxInput.value,
        horizon: horizonInput.value,
        farms: rows()
      }));
    } catch (error) {
      console.warn('Farm planner settings could not be saved:', error);
    }
  }

  function addRow(farm = {}) {
    const row = document.createElement('div');
    row.className = 'planner-farm-row';
    row.innerHTML = `
      <label>FARM NAME<input data-planner-name type="text" maxlength="70" placeholder="Farm name"></label>
      <label>BUY PRICE<input data-planner-cost inputmode="decimal" placeholder="e.g. 250m"></label>
      <label>NET PROFIT / DAY<input data-planner-income inputmode="decimal" placeholder="e.g. 35m"></label>
      <button type="button" class="planner-remove" aria-label="Remove farm">×</button>
    `;
    row.querySelector('[data-planner-name]').value = farm.name || '';
    row.querySelector('[data-planner-cost]').value = farm.costText || '';
    row.querySelector('[data-planner-income]').value = farm.incomeText || '';
    list.appendChild(row);
  }

  function restore() {
    try {
      const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) || 'null');
      if (!saved) return;
      if (typeof saved.balance === 'string') balanceInput.value = saved.balance;
      if (saved.max) maxInput.value = saved.max;
      if (saved.horizon) horizonInput.value = saved.horizon;
      if (Array.isArray(saved.farms) && saved.farms.length) {
        list.innerHTML = '';
        saved.farms.forEach(farm => addRow({
          name: farm.name,
          costText: Number.isFinite(farm.cost) ? String(farm.cost) : '',
          incomeText: Number.isFinite(farm.income) ? String(farm.income) : ''
        }));
      }
    } catch (error) {
      console.warn('Could not restore farm planner settings:', error);
    }
  }

  function simulate() {
    const startingBalance = parseMoney(balanceInput.value);
    const maxPurchases = Number(maxInput.value);
    const horizonDays = Number(horizonInput.value);
    const available = rows().filter(farm =>
      farm.name && Number.isFinite(farm.cost) && farm.cost > 0 &&
      Number.isFinite(farm.income) && farm.income > 0
    );

    if (!Number.isFinite(startingBalance) || startingBalance < 0) {
      summary.textContent = 'Enter a valid starting balance, for example 250M or 1.5B.';
      return;
    }
    if (!available.length) {
      summary.textContent = 'Add at least one farm with a name, a purchase price and a positive net profit per day.';
      order.innerHTML = '<li class="planner-empty">No farms to plan yet. Fill in the farm market on the left.</li>';
      stats.innerHTML = '<div><small>FINAL DAILY PROFIT</small><strong>—</strong></div><div><small>TIME TO FINAL FARM</small><strong>—</strong></div><div><small>FARMS PURCHASED</small><strong>0</strong></div>';
      chart.innerHTML = '<text x="360" y="125" text-anchor="middle">Add farm prices and daily profits to see the projection.</text>';
      return;
    }

    let cash = startingBalance;
    let dailyIncome = 0;
    let elapsedHours = 0;
    const remaining = available.map((farm, index) => ({ ...farm, index }));
    const purchases = [];
    const points = [{ day: 0, income: 0 }];

    while (purchases.length < maxPurchases && remaining.length) {
      const candidates = remaining.map(farm => {
        const hourlyIncome = dailyIncome / 24;
        const waitHours = cash >= farm.cost ? 0 :
          hourlyIncome > 0 ? (farm.cost - cash) / hourlyIncome : Infinity;
        const waitDays = waitHours / 24;
        // Prefer strong daily profit relative to the time needed to reach the purchase.
        const priority = farm.income / (Math.max(0, waitDays) + 1);
        return { farm, waitHours, waitDays, priority };
      }).filter(item => Number.isFinite(item.waitHours) &&
        elapsedHours + item.waitHours <= horizonDays * 24);

      if (!candidates.length) break;
      candidates.sort((a, b) =>
        b.priority - a.priority ||
        a.waitHours - b.waitHours ||
        b.farm.income - a.farm.income
      );

      const chosen = candidates[0];
      elapsedHours += chosen.waitHours;
      cash += dailyIncome * (chosen.waitHours / 24);
      cash -= chosen.farm.cost;
      dailyIncome += chosen.farm.income;

      purchases.push({
        ...chosen.farm,
        day: elapsedHours / 24,
        balanceAfter: cash,
        dailyIncome
      });
      points.push({ day: elapsedHours / 24, income: dailyIncome });
      remaining.splice(remaining.findIndex(farm => farm.index === chosen.farm.index), 1);
    }

    const finalDay = horizonDays;
    points.push({ day: finalDay, income: dailyIncome });
    const finalCash = cash + dailyIncome * Math.max(0, finalDay * 24 - elapsedHours) / 24;
    const finalText = purchases.length
      ? `Following this order, your farms reach ${formatMoney(dailyIncome)} net per day after about ${formatDays(elapsedHours / 24)}, starting from ${formatMoney(startingBalance)}.`
      : 'No farm can be afforded within the selected horizon using the entered income assumptions.';

    summary.textContent = finalText;
    stats.innerHTML = `
      <div><small>FINAL DAILY PROFIT</small><strong>${formatMoney(dailyIncome)}</strong></div>
      <div><small>TIME TO LAST PURCHASE</small><strong>${purchases.length ? formatDays(elapsedHours / 24) : '—'}</strong></div>
      <div><small>FARMS PURCHASED</small><strong>${purchases.length} / ${maxPurchases}</strong></div>
    `;

    order.innerHTML = purchases.length ? purchases.map(farm => `
      <li>
        <span class="planner-order-thumb" aria-hidden="true">▥</span>
        <div class="planner-order-main">
          <strong>${escapeHTML(farm.name)}</strong>
          <small>${farm.day < 0.005 ? 'Now' : 'After ' + formatDays(farm.day)} · Buy for ${formatMoney(farm.cost)}</small>
        </div>
        <div class="planner-order-income">
          <small>THEN / DAY</small>
          <strong>${formatMoney(farm.dailyIncome)}</strong>
        </div>
      </li>
    `).join('') : '<li class="planner-empty">Try adding a starting farm income, lowering a purchase price, or extending the plan horizon.</li>';

    drawChart(points, horizonDays);
    save();
    if (purchases.length < Math.min(maxPurchases, available.length)) {
      const note = document.createElement('p');
      note.className = 'planner-empty';
      note.textContent = 'The plan stopped when no remaining farm could be afforded before the selected horizon.';
      order.appendChild(note);
    }
    void finalCash;
  }

  function formatDays(days) {
    if (days < 0.005) return 'now';
    if (days < 1) return (days * 24).toFixed(1) + ' hours';
    return days.toFixed(1) + ' days';
  }

  function drawChart(points, horizon) {
    const width = 720, height = 250;
    const left = 58, right = 690, top = 20, bottom = 210;
    const maxIncome = Math.max(1, ...points.map(point => point.income)) * 1.12;
    const x = day => left + (day / horizon) * (right - left);
    const y = income => bottom - (income / maxIncome) * (bottom - top);
    const path = points.map((point, index) =>
      (index ? 'L' : 'M') + x(point.day).toFixed(1) + ' ' + y(point.income).toFixed(1)
    ).join(' ');
    const area = path + ` L ${x(horizon)} ${bottom} L ${left} ${bottom} Z`;
    const grid = [0, .5, 1].map(fraction => {
      const yy = bottom - fraction * (bottom - top);
      return `<line class="planner-gridline" x1="${left}" y1="${yy}" x2="${right}" y2="${yy}"/><text x="${left - 9}" y="${yy + 4}" text-anchor="end">${escapeHTML(formatMoney(maxIncome * fraction))}</text>`;
    }).join('');
    const days = [0, .25, .5, .75, 1].map(fraction => {
      const xx = left + fraction * (right - left);
      return `<text x="${xx}" y="235" text-anchor="middle">${Math.round(horizon * fraction)}d</text>`;
    }).join('');
    const dots = points.slice(1, -1).map(point =>
      `<circle class="planner-dot" cx="${x(point.day)}" cy="${y(point.income)}" r="5"/>`
    ).join('');
    chart.innerHTML = `${grid}${days}<path class="planner-area" d="${area}"/><path class="planner-line" d="${path}"/>${dots}`;
  }

  $('addPlannerFarm')?.addEventListener('click', () => {
    addRow();
    save();
  });

  list.addEventListener('click', event => {
    const button = event.target.closest('.planner-remove');
    if (!button) return;
    const allRows = list.querySelectorAll('.planner-farm-row');
    if (allRows.length <= 1) {
      const row = button.closest('.planner-farm-row');
      row.querySelectorAll('input').forEach(input => input.value = '');
    } else {
      button.closest('.planner-farm-row').remove();
    }
    save();
  });

  list.addEventListener('input', save);
  balanceInput.addEventListener('input', save);
  maxInput.addEventListener('change', save);
  horizonInput.addEventListener('change', save);
  $('runFarmPlan')?.addEventListener('click', simulate);

  restore();
  simulate();
})();