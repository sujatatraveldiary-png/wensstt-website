(() => {
  'use strict';
  const $ = id => document.getElementById(id);
  const list = $('plannerFarmList');
  if (!list) return;
  const STORAGE_KEY = 'wensstt-farm-planner-v2';
  const balanceInput = $('plannerBalance'), goalInput = $('plannerGoal');
  const maxInput = $('plannerMaxPurchases'), horizonInput = $('plannerHorizon');
  const summary = $('plannerSummary'), stats = $('plannerStats');
  const order = $('plannerOrder'), chart = $('plannerChart');

  const parseMoney = value => {
    const raw = String(value ?? '').trim().toLowerCase().replace(/[, $]/g, '');
    const match = raw.match(/^([0-9]*\.?[0-9]+)([kmbt]?)$/);
    if (!match) return NaN;
    return Number(match[1]) * ({'':1,k:1e3,m:1e6,b:1e9,t:1e12}[match[2]]);
  };
  const formatMoney = value => {
    if (!Number.isFinite(value)) return '—';
    const abs = Math.abs(value);
    if (abs >= 1e12) return '$' + (value/1e12).toFixed(2).replace(/\.?0+$/,'') + 'T';
    if (abs >= 1e9) return '$' + (value/1e9).toFixed(2).replace(/\.?0+$/,'') + 'B';
    if (abs >= 1e6) return '$' + (value/1e6).toFixed(2).replace(/\.?0+$/,'') + 'M';
    if (abs >= 1e3) return '$' + (value/1e3).toFixed(2).replace(/\.?0+$/,'') + 'K';
    return '$' + Math.round(value).toLocaleString('en-US');
  };
  const escapeHTML = value => String(value).replace(/[&<>"']/g, c => ({
    '&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'
  })[c]);

  function rows() {
    return [...list.querySelectorAll('.planner-farm-row')].map(row => ({
      name: row.querySelector('[data-planner-name]').value.trim(),
      costText: row.querySelector('[data-planner-cost]').value.trim(),
      incomeText: row.querySelector('[data-planner-income]').value.trim(),
      cost: parseMoney(row.querySelector('[data-planner-cost]').value),
      income: parseMoney(row.querySelector('[data-planner-income]').value)
    }));
  }
  function save() {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify({
        balance:balanceInput.value, goal:goalInput.value, max:maxInput.value,
        horizon:horizonInput.value,
        farms:rows().map(f=>({name:f.name,costText:f.costText,incomeText:f.incomeText}))
      }));
    } catch(e) { console.warn('Farm planner settings could not be saved:',e); }
  }
  function addRow(farm={}) {
    const row=document.createElement('div');
    row.className='planner-farm-row';
    row.innerHTML = \`
      <label>FARM NAME<input data-planner-name type="text" maxlength="70" placeholder="Farm name"></label>
      <label>BUY PRICE<input data-planner-cost inputmode="decimal" placeholder="e.g. 250m"></label>
      <label>NET PROFIT / DAY<input data-planner-income inputmode="decimal" placeholder="e.g. 35m"></label>
      <button type="button" class="planner-remove" aria-label="Remove farm">×</button>\`;
    row.querySelector('[data-planner-name]').value=farm.name||'';
    row.querySelector('[data-planner-cost]').value=farm.costText||'';
    row.querySelector('[data-planner-income]').value=farm.incomeText||'';
    list.appendChild(row);
  }
  function restore() {
    try {
      const saved=JSON.parse(
        localStorage.getItem(STORAGE_KEY) ||
        localStorage.getItem('wensstt-farm-planner-v1') ||
        'null'
      );
      if(!saved)return;
      if(typeof saved.balance==='string')balanceInput.value=saved.balance;
      if(typeof saved.goal==='string')goalInput.value=saved.goal;
      if(saved.max)maxInput.value=saved.max;
      if(saved.horizon)horizonInput.value=saved.horizon;
      if(Array.isArray(saved.farms)&&saved.farms.length){
        list.innerHTML='';
        saved.farms.forEach(addRow);
      }
    } catch(e){console.warn('Could not restore farm planner settings:',e);}
  }
  function formatDays(days) {
    if(!Number.isFinite(days))return 'Not reached';
    if(days<.005)return 'Already there';
    if(days<1)return (days*24).toFixed(1)+' hours';
    return days.toFixed(1)+' days';
  }
  function showStats(daily,time,bought,balance) {
    stats.innerHTML = \`
      <div><small>DAILY FARM INCOME</small><strong>\${formatMoney(daily)}</strong></div>
      <div><small>TIME TO YOUR GOAL</small><strong>\${time}</strong></div>
      <div><small>FARMS TO BUY</small><strong>\${bought}</strong></div>
      <div><small>PROJECTED BALANCE</small><strong>\${formatMoney(balance)}</strong></div>\`;
  }

  function simulate() {
    const start=parseMoney(balanceInput.value), goal=parseMoney(goalInput.value);
    const maxPurchases=Number(maxInput.value), horizon=Number(horizonInput.value);
    const available=rows().filter(f=>f.name&&Number.isFinite(f.cost)&&f.cost>0&&Number.isFinite(f.income)&&f.income>0);
    if(!Number.isFinite(start)||start<0){summary.textContent='Enter a valid current balance, such as 250M or 1.5B.';return;}
    if(!Number.isFinite(goal)||goal<=0){summary.textContent='Enter a valid goal balance, such as 5B or 10B.';return;}

    let cash=start, daily=0, elapsed=0, reached=cash>=goal, goalDay=reached?0:Infinity;
    const remaining=available.map((f,index)=>({...f,index}));
    const purchases=[], points=[{day:0,income:0}];

    while(!reached&&purchases.length<maxPurchases&&remaining.length){
      const candidates=remaining.map(f=>{
        const wait=cash>=f.cost?0:daily>0?(f.cost-cash)/daily:Infinity;
        return {farm:f,wait,priority:f.income/(Math.max(0,wait)+1)};
      }).filter(x=>Number.isFinite(x.wait)&&elapsed+x.wait<=horizon);
      candidates.sort((a,b)=>b.priority-a.priority||a.wait-b.wait||b.farm.income-a.farm.income);
      const next=candidates[0];
      const toGoal=daily>0?(goal-cash)/daily:Infinity;
      const left=horizon-elapsed;
      if(Number.isFinite(toGoal)&&toGoal>=0&&(!next||toGoal<=next.wait)&&toGoal<=left){
        cash+=daily*toGoal; elapsed+=toGoal; reached=true; goalDay=elapsed;
        points.push({day:elapsed,income:daily}); break;
      }
      if(!next)break;
      cash+=daily*next.wait; elapsed+=next.wait;
      if(cash+0.0001<next.farm.cost)break;
      cash-=next.farm.cost; daily+=next.farm.income;
      purchases.push({name:next.farm.name,cost:next.farm.cost,income:next.farm.income,day:elapsed,balanceAfter:cash,dailyIncome:daily});
      points.push({day:elapsed,income:daily});
      remaining.splice(remaining.findIndex(f=>f.index===next.farm.index),1);
      if(cash>=goal){reached=true;goalDay=elapsed;}
    }
    if(!reached&&daily>0){
      const toGoal=(goal-cash)/daily;
      if(toGoal>=0&&elapsed+toGoal<=horizon){
        cash+=daily*toGoal;elapsed+=toGoal;reached=true;goalDay=elapsed;
        points.push({day:elapsed,income:daily});
      }
    }
    const projected=cash+daily*Math.max(0,horizon-elapsed);
    summary.textContent=reached
      ? \`Goal reached! Starting from \${formatMoney(start)}, this roadmap gets you to \${formatMoney(goal)} in about \${formatDays(goalDay)}.\`
      : daily>0
        ? \`Your farms grow to \${formatMoney(daily)} net per day. Projected balance after \${horizon} days: \${formatMoney(projected)}. Your \${formatMoney(goal)} goal is not reached within this plan yet.\`
        : 'No purchase path is possible yet. Add valid farm prices and net daily profits, and make sure at least one farm is affordable from your starting balance.';
    showStats(daily,reached?formatDays(goalDay):'Not reached',purchases.length+' / '+maxPurchases,projected);

    order.innerHTML=purchases.length?purchases.map((f,i)=>\`
      <li class="planner-roadmap-step">
        <span class="planner-order-thumb" aria-hidden="true">▥</span>
        <div class="planner-order-main">
          <strong>\${i+1}. \${escapeHTML(f.name)}</strong>
          <small>\${f.day<.005?'Buy now':'Save for '+formatDays(f.day)} · Cost \${formatMoney(f.cost)} · Balance after purchase \${formatMoney(f.balanceAfter)}</small>
        </div>
        <div class="planner-order-income"><small>NEW DAILY INCOME</small><strong>\${formatMoney(f.dailyIncome)}</strong></div>
      </li>\`).join(''):'<li class="planner-empty">Your purchase roadmap appears here after you enter farm prices and net daily profits.</li>';
    if(reached){
      const step=document.createElement('li');step.className='planner-goal-step';
      step.innerHTML=\`<strong>★ GOAL REACHED</strong><span>\${formatMoney(goal)} in \${formatDays(goalDay)}</span>\`;
      order.appendChild(step);
    }else if(purchases.length<Math.min(maxPurchases,available.length)){
      const note=document.createElement('li');note.className='planner-empty';
      note.textContent='The roadmap stops when no remaining farm can be afforded within the selected horizon, or when the purchase limit is reached.';
      order.appendChild(note);
    }
    drawChart(points,horizon,goalDay);save();
  }

  function drawChart(points,horizon,goalDay) {
    const left=58,right=690,top=20,bottom=210;
    const maxIncome=Math.max(1,...points.map(p=>p.income))*1.12;
    const x=day=>left+(day/horizon)*(right-left);
    const y=income=>bottom-(income/maxIncome)*(bottom-top);
    const path=points.map((p,i)=>(i?'L':'M')+x(p.day).toFixed(1)+' '+y(p.income).toFixed(1)).join(' ');
    const last=points[points.length-1];
    const area=path+\` L \${x(last.day)} \${bottom} L \${left} \${bottom} Z\`;
    const grid=[0,.5,1].map(f=>{
      const yy=bottom-f*(bottom-top);
      return \`<line class="planner-gridline" x1="\${left}" y1="\${yy}" x2="\${right}" y2="\${yy}"/><text x="\${left-9}" y="\${yy+4}" text-anchor="end">\${escapeHTML(formatMoney(maxIncome*f))}</text>\`;
    }).join('');
    const days=[0,.25,.5,.75,1].map(f=>{
      const xx=left+f*(right-left);
      return \`<text x="\${xx}" y="235" text-anchor="middle">\${Math.round(horizon*f)}d</text>\`;
    }).join('');
    const dots=points.slice(1).map(p=>\`<circle class="planner-dot" cx="\${x(p.day)}" cy="\${y(p.income)}" r="5"/>\`).join('');
    const marker=Number.isFinite(goalDay)&&goalDay<=horizon
      ? \`<line class="planner-goal-line" x1="\${x(goalDay)}" y1="\${top}" x2="\${x(goalDay)}" y2="\${bottom}"/>\`
      : '';
    chart.innerHTML=grid+days+\`<path class="planner-area" d="\${area}"/><path class="planner-line" d="\${path}"/>\`+dots+marker;
  }

  $('addPlannerFarm')?.addEventListener('click',()=>{addRow();save();});
  list.addEventListener('click',event=>{
    const button=event.target.closest('.planner-remove');if(!button)return;
    const all=list.querySelectorAll('.planner-farm-row');
    if(all.length<=1)button.closest('.planner-farm-row').querySelectorAll('input').forEach(input=>input.value='');
    else button.closest('.planner-farm-row').remove();
    save();
  });
  list.addEventListener('input',save);
  balanceInput.addEventListener('input',save);
  goalInput.addEventListener('input',save);
  maxInput.addEventListener('change',save);
  horizonInput.addEventListener('change',save);
  $('runFarmPlan')?.addEventListener('click',simulate);
  restore();simulate();
})();