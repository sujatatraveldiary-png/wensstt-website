(() => {
  'use strict';
  const $ = id => document.getElementById(id);
  const balanceInput=$('plannerBalance'), goalInput=$('plannerGoal');
  const summary=$('plannerSummary'), stats=$('plannerStats');
  const catalogEl=$('plannerFarmCatalog'), order=$('plannerOrder'), chart=$('plannerChart');
  if(!balanceInput||!goalInput||!catalogEl||!order||!chart)return;

  // Only figures explicitly supplied for Wensstt builds are listed here.
  // null means the figure has not been verified and must not be guessed.
  const catalogue=[
    {name:'Wensstt Moss Farm · 20 Mod',price:600e6,profitDay:null,known:'Purchase price: $600M',missing:'Net daily profit not confirmed'},
    {name:'Wensstt Moss Farm · 40 Mod',price:1.2e9,profitDay:null,known:'Purchase price: $1.2B',missing:'Net daily profit not confirmed'},
    {name:'Wensstt Moss Farm · 60 Mod',price:1.8e9,profitDay:null,known:'Purchase price: $1.8B',missing:'Net daily profit not confirmed'},
    {name:'Mossy Cobblestone · 20 Mod',price:900e6,profitDay:null,known:'Purchase price: $900M',missing:'Net daily profit not confirmed'},
    {name:'Mossy Cobblestone · 40 Mod',price:1.8e9,profitDay:null,known:'Purchase price: $1.8B',missing:'Net daily profit not confirmed'},
    {name:'Mossy Cobblestone · 60 Mod',price:2.7e9,profitDay:null,known:'Purchase price: $2.7B',missing:'Net daily profit not confirmed'},
    {name:'Wensstt Sugarcane Base · 40 Mod',price:null,profitDay:475.2e6,known:'Pure profit: $19.8M/hour ($475.2M/day)',missing:'Purchase price not confirmed'},
    {name:'Wensstt Bamboo Farm · 8 Mod',price:null,profitDay:24e6,known:'Pure profit: $1M/hour ($24M/day)',missing:'Purchase price not confirmed'},
    {name:'Wensstt Berry Farm · 6 Mod',price:null,profitDay:null,known:'Supplied profit scenarios: $18.4M–$36.9M/hour',missing:'Purchase price and selected net-profit scenario not confirmed'},
    {name:'Wensstt Moss Farm · 100 Mod',price:null,profitDay:null,known:'Output/revenue supplied: $48M/hour',missing:'Purchase price and net profit not confirmed; revenue is not profit'},
    {name:'Mossy Cobblestone Factory V2 · 100 Mod',price:null,profitDay:null,known:'Stated revenue: $77.28M/hour',missing:'Purchase price and net profit not confirmed; revenue is not profit'}
  ];
  const parseMoney=value=>{
    const m=String(value||'').trim().toLowerCase().replace(/[$,\s]/g,'').match(/^(\d+(?:\.\d+)?)([kmbt]?)$/);
    return m?Number(m[1])*({'':1,k:1e3,m:1e6,b:1e9,t:1e12}[m[2]]):NaN;
  };
  const money=n=>{
    if(!Number.isFinite(n))return '—';
    const a=Math.abs(n),u=a>=1e12?'T':a>=1e9?'B':a>=1e6?'M':a>=1e3?'K':'';
    const d=u? n/({'T':1e12,'B':1e9,'M':1e6,'K':1e3}[u]):n;
    return '$'+(u?d.toFixed(2).replace(/\.?0+$/,'')+u:Math.round(d).toLocaleString('en-US'));
  };
  const safe=s=>String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
  function save(){
    try{localStorage.setItem('wensstt-farm-planner-goal',JSON.stringify({balance:balanceInput.value,goal:goalInput.value}));}catch{}
  }
  function restore(){
    try{
      const d=JSON.parse(localStorage.getItem('wensstt-farm-planner-goal')||'null');
      if(d){if(d.balance)balanceInput.value=d.balance;if(d.goal)goalInput.value=d.goal;}
    }catch{}
  }
  function renderCatalogue(){
    catalogEl.innerHTML=catalogue.map(f=>{
      const complete=Number.isFinite(f.price)&&Number.isFinite(f.profitDay);
      return '<article class="planner-catalog-card"><div class="planner-catalog-card-top"><strong>'+safe(f.name)+'</strong><span class="planner-data-status '+(complete?'is-ready':'is-missing')+'">'+(complete?'READY':'DATA NEEDED')+'</span></div><p>'+safe(f.known)+'</p><small>'+safe(f.missing||'')+'</small></article>';
    }).join('');
  }
  function setStats(daily,time,count,projected){
    stats.innerHTML='<div><small>DAILY FARM INCOME</small><strong>'+money(daily)+'</strong></div><div><small>TIME TO YOUR GOAL</small><strong>'+time+'</strong></div><div><small>FARMS TO BUY</small><strong>'+count+'</strong></div><div><small>PROJECTED BALANCE</small><strong>'+money(projected)+'</strong></div>';
  }
  function draw(points,start,goal){
    const L=60,R=690,T=20,B=210;
    const max=Math.max(goal,...points.map(p=>p.balance),start,1);
    const x=day=>L+(day/Math.max(1,points[points.length-1].day||1))*(R-L);
    const y=v=>B-(v/max)*(B-T);
    const path=points.map((p,i)=>(i?'L':'M')+x(p.day)+' '+y(p.balance)).join(' ');
    const area=path+' L '+x(points[points.length-1].day)+' '+B+' L '+L+' '+B+' Z';
    const grid=[0,.5,1].map(f=>'<line class="planner-gridline" x1="'+L+'" y1="'+y(max*f)+'" x2="'+R+'" y2="'+y(max*f)+'"/><text x="'+(L-8)+'" y="'+(y(max*f)+4)+'" text-anchor="end">'+safe(money(max*f))+'</text>').join('');
    const dots=points.slice(1).map(p=>'<circle class="planner-dot" cx="'+x(p.day)+'" cy="'+y(p.balance)+'" r="5"/>').join('');
    chart.innerHTML=grid+'<path class="planner-area" d="'+area+'"/><path class="planner-line" d="'+path+'"/>'+dots;
  }
  function plan(){
    const start=parseMoney(balanceInput.value),goal=parseMoney(goalInput.value);
    if(!Number.isFinite(start)||start<0){summary.textContent='Enter a valid current balance, for example 75M.';return;}
    if(!Number.isFinite(goal)||goal<=0){summary.textContent='Enter a valid goal balance, for example 1B or 10B.';return;}
    if(start>=goal){
      summary.textContent='You have already reached your goal. Your current balance is '+money(start)+'.';
      setStats(0,'Already reached','0',start);order.innerHTML='<li class="planner-goal-step"><strong>★ GOAL REACHED</strong><span>'+money(goal)+'</span></li>';draw([{day:0,balance:start}],start,goal);save();return;
    }
    const eligible=catalogue.filter(f=>Number.isFinite(f.price)&&Number.isFinite(f.profitDay)&&f.price>0&&f.profitDay>0);
    const missing=catalogue.filter(f=>!Number.isFinite(f.price)||!Number.isFinite(f.profitDay));
    if(!eligible.length){
      summary.textContent='Your goal is '+money(goal)+'. The Wensstt catalogue is loaded, but none of its entries currently has BOTH a confirmed purchase price and a confirmed net daily profit. I have not guessed missing values, so a trustworthy buying order cannot be calculated yet.';
      setStats(0,'Waiting for verified data','0',start);
      order.innerHTML='<li class="planner-empty">No farms can be recommended until their missing figures are confirmed. The catalogue above shows exactly what is known and what is missing.</li>';
      draw([{day:0,balance:start}],start,goal);save();return;
    }
    let cash=start,day=0,daily=0;const remaining=eligible.slice(),bought=[],points=[{day,balance:cash}];
    while(cash<goal&&remaining.length&&bought.length<20){
      const choices=remaining.map(f=>({f,wait:cash>=f.price?0:daily>0?(f.price-cash)/daily:Infinity}))
        .filter(x=>Number.isFinite(x.wait))
        .sort((a,b)=>a.wait-b.wait||(b.f.profitDay/ b.f.price)-(a.f.profitDay/a.f.price));
      if(!choices.length)break;
      const next=choices[0];cash+=daily*next.wait;day+=next.wait;
      if(cash<next.f.price)break;
      cash-=next.f.price;daily+=next.f.profitDay;
      bought.push({f:next.f,day,cash,daily});remaining.splice(remaining.indexOf(next.f),1);
      points.push({day,balance:cash});
    }
    let reached=false,goalDay=Infinity;
    if(cash>=goal){reached=true;goalDay=day;}
    else if(daily>0){goalDay=day+(goal-cash)/daily;reached=true;points.push({day:goalDay,balance:goal});}
    const projected=reached?goal:cash;
    summary.textContent=reached?'Recommended route: buy '+bought.length+' farm'+(bought.length===1?'':'s')+' and reinvest their net daily profit. Estimated time to '+money(goal)+': '+(goalDay<1?(goalDay*24).toFixed(1)+' hours':goalDay.toFixed(1)+' days')+'.':'The verified catalogue farms cannot currently reach this goal with the available data.';
    setStats(daily,reached?(goalDay<1?(goalDay*24).toFixed(1)+' hours':goalDay.toFixed(1)+' days'):'Not reached',String(bought.length),projected);
    order.innerHTML=bought.map((b,i)=>'<li class="planner-roadmap-step"><span class="planner-order-thumb">▥</span><div class="planner-order-main"><strong>'+ (i+1)+'. '+safe(b.f.name)+'</strong><small>'+(b.day<.005?'Buy now':'Save for '+(b.day<1?(b.day*24).toFixed(1)+' hours':b.day.toFixed(1)+' days'))+' · Cost '+money(b.f.price)+' · Balance after purchase '+money(b.cash)+'</small></div><div class="planner-order-income"><small>NEW DAILY INCOME</small><strong>'+money(b.daily)+'</strong></div></li>').join('');
    if(reached)order.innerHTML+='<li class="planner-goal-step"><strong>★ GOAL REACHED</strong><span>'+money(goal)+' · '+(goalDay<1?(goalDay*24).toFixed(1)+' hours':goalDay.toFixed(1)+' days')+'</span></li>';
    if(missing.length)order.innerHTML+='<li class="planner-empty">Some catalogue farms are excluded because their purchase price or net daily profit is still unverified.</li>';
    draw(points,start,goal);save();
  }
  $('runFarmPlan').addEventListener('click',plan);
  balanceInput.addEventListener('input',save);goalInput.addEventListener('input',save);
  balanceInput.addEventListener('keydown',e=>{if(e.key==='Enter')plan();});
  goalInput.addEventListener('keydown',e=>{if(e.key==='Enter')plan();});
  restore();renderCatalogue();plan();
})();