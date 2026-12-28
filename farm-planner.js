(() => {
  'use strict';
  const $ = id => document.getElementById(id);
  const balanceInput=$('plannerBalance'), goalInput=$('plannerGoal');
  const summary=$('plannerSummary'), stats=$('plannerStats');
  const catalogEl=$('plannerFarmCatalog'), order=$('plannerOrder'), chart=$('plannerChart');
  const runButton=$('runFarmPlan');
  if(!balanceInput||!goalInput||!catalogEl||!order||!chart||!runButton)return;

  // Rates below are taken from the figures supplied for Wensstt.
  // The 20/40/60 Mod Mossy Cobble prices are treated as purchase prices.
  // $55.2M/hour is the supplied 100 Mod crafter rate, scaled by module count.
  const catalogue=[
    {name:'Wensstt Mossy Cobble Crafter · 20 Mod',price:900e6,profitDay:11.04e6*24,rate:'$11.04M/hour · scaled from supplied 100 Mod rate'},
    {name:'Wensstt Mossy Cobble Crafter · 40 Mod',price:1.8e9,profitDay:22.08e6*24,rate:'$22.08M/hour · scaled from supplied 100 Mod rate'},
    {name:'Wensstt Mossy Cobble Crafter · 60 Mod',price:2.7e9,profitDay:33.12e6*24,rate:'$33.12M/hour · scaled from supplied 100 Mod rate'}
  ];
  const additional=[
    {name:'Wensstt Sugarcane Base · 40 Mod',rate:'$19.8M/hour pure profit · $475.2M/day',note:'Purchase price not supplied in the planner data.'},
    {name:'Wensstt Bamboo Farm · 8 Mod',rate:'About $1M/hour pure profit · $24M/day',note:'Purchase price not supplied in the planner data.'},
    {name:'Wensstt Berry Farm · 6 Mod',rate:'$18.4M–$36.9M/hour supplied profit scenarios',note:'Purchase price not supplied; choose a scenario before using it in a buying calculation.'},
    {name:'Wensstt Nametag Crafter',rate:'650,000 nametags/hour × $100 = $65M/hour calculated sales value',note:'This is calculated revenue, not confirmed net profit; excluded from buying calculations.'},
    {name:'Wensstt Moss Farm · 100 Mod',rate:'$48M/hour stated revenue',note:'Revenue is not net profit; excluded from buying calculations.'},
    {name:'Mossy Cobblestone Factory V2 · 100 Mod',rate:'$77.28M/hour stated revenue',note:'Revenue is not net profit; excluded from buying calculations.'}
  ];
  const parseMoney=value=>{
    const m=String(value||'').trim().toLowerCase().replace(/[$,\s]/g,'').match(/^(\d+(?:\.\d+)?)([kmbt]?)$/);
    return m?Number(m[1])*({'':1,k:1e3,m:1e6,b:1e9,t:1e12}[m[2]]):NaN;
  };
  const money=n=>{
    if(!Number.isFinite(n))return '—';
    const a=Math.abs(n),u=a>=1e12?'T':a>=1e9?'B':a>=1e6?'M':a>=1e3?'K':'';
    const d=u?n/({'T':1e12,'B':1e9,'M':1e6,'K':1e3}[u]):n;
    return '$'+(u?d.toFixed(2).replace(/\.?0+$/,'')+u:Math.round(d).toLocaleString('en-US'));
  };
  const safe=s=>String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
  function save(){try{localStorage.setItem('wensstt-farm-planner-goal',JSON.stringify({balance:balanceInput.value,goal:goalInput.value}));}catch{}}
  function restore(){try{const d=JSON.parse(localStorage.getItem('wensstt-farm-planner-goal')||'null');if(d){if(d.balance)balanceInput.value=d.balance;if(d.goal)goalInput.value=d.goal;}}catch{}}
  function renderCatalogue(){
    catalogEl.innerHTML=
      '<div class="planner-catalog-grid">'+
      catalogue.map(f=>'<article class="planner-catalog-card"><strong>'+safe(f.name)+'</strong><p>Buy price: '+money(f.price)+'</p><small>Net income: '+money(f.profitDay/24)+'/hour · '+money(f.profitDay)+'/day</small></article>').join('')+
      '</div>'+
      '<section class="planner-reference-rates" aria-label="Other supplied Wensstt rates">'+
        '<h4>Other supplied Wensstt rates</h4>'+
        '<div class="planner-reference-rate-grid">'+
        additional.map(f=>'<article class="planner-reference-rate"><strong>'+safe(f.name)+'</strong><span>'+safe(f.rate)+'</span><small>'+safe(f.note)+'</small></article>').join('')+
        '</div>'+
      '</section>';
  }
  function setStats(daily,time,count,projected){
    stats.innerHTML='<div><small>DAILY FARM INCOME</small><strong>'+money(daily)+'</strong></div><div><small>TIME TO YOUR GOAL</small><strong>'+time+'</strong></div><div><small>FARMS TO BUY</small><strong>'+count+'</strong></div><div><small>PROJECTED BALANCE</small><strong>'+money(projected)+'</strong></div>';
  }
  function draw(points,start,goal){
    const L=78,R=690,T=20,B=210;
    const lastDay=Math.max(1,points[points.length-1].day||1);
    const max=Math.max(goal,...points.map(p=>p.balance),start,1);
    const x=day=>L+(day/lastDay)*(R-L),y=v=>B-(v/max)*(B-T);
    const path=points.map((p,i)=>(i?'L':'M')+x(p.day)+' '+y(p.balance)).join(' ');
    const area=path+' L '+x(points[points.length-1].day)+' '+B+' L '+L+' '+B+' Z';
    const grid=[0,.5,1].map(v=>'<line class="planner-gridline" x1="'+L+'" y1="'+y(max*v)+'" x2="'+R+'" y2="'+y(max*v)+'"/><text x="'+(L-8)+'" y="'+(y(max*v)+4)+'" text-anchor="end">'+safe(money(max*v))+'</text>').join('');
    const dots=points.slice(1).map(p=>'<circle class="planner-dot" cx="'+x(p.day)+'" cy="'+y(p.balance)+'" r="5"/>').join('');
    chart.innerHTML=grid+'<path class="planner-area" d="'+area+'"/><path class="planner-line" d="'+path+'"/>'+dots;
  }
  function plan(){
    const start=parseMoney(balanceInput.value),goal=parseMoney(goalInput.value);
    if(!Number.isFinite(start)||start<0){summary.textContent='Enter a valid current balance, e.g. 75M.';return;}
    if(!Number.isFinite(goal)||goal<=0){summary.textContent='Enter a valid goal balance, e.g. 1B or 20B.';return;}
    if(start>=goal){summary.textContent='Goal reached — your current balance is already '+money(start)+'.';setStats(0,'Already reached',0,start);order.innerHTML='<li class="planner-goal-step"><strong>★ GOAL REACHED</strong><span>'+money(goal)+'</span></li>';draw([{day:0,balance:start}],start,goal);save();return;}

    let cash=start,day=0,daily=0;
    const remaining=catalogue.slice(),bought=[],points=[{day,balance:cash}];
    // Greedy reinvestment: buy the farm that can be afforded soonest;
    // when several are immediately affordable, prefer the best daily return per dollar.
    while(cash<goal&&remaining.length&&bought.length<30){
      const choices=remaining.map(f=>({f,wait:cash>=f.price?0:daily>0?(f.price-cash)/daily:Infinity}))
        .filter(x=>Number.isFinite(x.wait))
        .sort((a,b)=>a.wait-b.wait||(b.f.profitDay/b.f.price)-(a.f.profitDay/a.f.price));
      if(!choices.length)break;
      const next=choices[0];
      cash+=daily*next.wait;day+=next.wait;
      if(cash<next.f.price)break;
      cash-=next.f.price;daily+=next.f.profitDay;
      bought.push({f:next.f,day,cash,daily});
      remaining.splice(remaining.indexOf(next.f),1);
      points.push({day,balance:cash});
    }
    let goalDay=Infinity;
    if(cash>=goal)goalDay=day;
    else if(daily>0){goalDay=day+(goal-cash)/daily;points.push({day:goalDay,balance:goal});}
    const reached=Number.isFinite(goalDay);
    const time=reached?(goalDay<1?(goalDay*24).toFixed(1)+' hours':goalDay.toFixed(1)+' days'):'Not reached with available farm prices';
    summary.textContent=reached
      ?'Your '+money(start)+' balance can grow to '+money(goal)+'. Follow the purchase order below and reinvest the listed daily farm income. Estimates assume continuous operation and unchanged rates.'
      :'The available listed farms do not reach '+money(goal)+' yet. The roadmap shows the best purchases possible from your starting balance; more confirmed farm prices can extend it.';
    setStats(daily,time,bought.length,reached?goal:cash);
    order.innerHTML=bought.map((b,i)=>'<li class="planner-roadmap-step"><span class="planner-order-thumb">▥</span><div class="planner-order-main"><strong>'+(i+1)+'. '+safe(b.f.name)+'</strong><small>'+(b.day<.005?'Buy now':'Save for '+(b.day<1?(b.day*24).toFixed(1)+' hours':b.day.toFixed(1)+' days'))+' · Cost '+money(b.f.price)+' · Balance after purchase '+money(b.cash)+'</small></div><div class="planner-order-income"><small>NEW DAILY INCOME</small><strong>'+money(b.daily)+'</strong></div></li>').join('');
    if(reached)order.innerHTML+='<li class="planner-goal-step"><strong>★ GOAL REACHED</strong><span>'+money(goal)+' · '+time+'</span></li>';
    if(!bought.length)order.innerHTML='<li class="planner-empty">Your starting balance is below the cheapest listed farm. Save until you can afford '+money(Math.min(...catalogue.map(f=>f.price)))+' for the first listed purchase.</li>';
    draw(points,start,goal);save();
  }
  runButton.addEventListener('click',plan);
  balanceInput.addEventListener('input',save);goalInput.addEventListener('input',save);
  balanceInput.addEventListener('keydown',e=>{if(e.key==='Enter')plan();});
  goalInput.addEventListener('keydown',e=>{if(e.key==='Enter')plan();});
  restore();renderCatalogue();plan();
})();