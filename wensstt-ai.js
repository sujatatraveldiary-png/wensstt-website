
(() => {
  'use strict';

  const DISCORD = 'https://discord.gg/wensstt';
  const AVATAR = 'assets/wensstt-ai-avatar.webp';

  const styles = `
    #wensstt-ai-launcher {
      position: fixed;
      right: 24px;
      bottom: 24px;
      z-index: 99990;
      width: 66px;
      height: 66px;
      padding: 4px;
      border: 3px solid #d9e8d4;
      border-radius: 50%;
      background: #183a2b;
      box-shadow: 0 8px 28px #071b1370;
      cursor: pointer;
      transition: transform .2s;
    }
    #wensstt-ai-launcher:hover { transform: scale(1.08); }
    #wensstt-ai-launcher img {
      width: 100%; height: 100%; object-fit: cover;
      border-radius: 50%;
    }
    #wensstt-ai-window {
      position: fixed;
      z-index: 99999;
      right: 24px;
      bottom: 102px;
      width: min(390px, calc(100vw - 28px));
      height: min(570px, calc(100vh - 130px));
      display: none;
      flex-direction: column;
      overflow: hidden;
      border: 1px solid #d8e2d5;
      border-radius: 18px;
      background: #fffdf5;
      color: #183a2b;
      box-shadow: 0 18px 65px #071b1345;
      font-family: Nunito, Arial, sans-serif;
    }
    #wensstt-ai-window.open { display: flex; }
    .wai-header {
      display: flex; align-items: center; gap: 11px;
      padding: 14px 16px;
      background: #183a2b; color: white;
    }
    .wai-avatar {
      width: 43px; height: 43px; border-radius: 50%;
      object-fit: cover; border: 2px solid #dcebdc;
      background: #fff;
    }
    .wai-heading { flex: 1; min-width: 0; }
    .wai-heading strong { display: block; font-size: 16px; }
    .wai-heading small { color: #c4d8c9; font-size: 11px; }
    .wai-close {
      border: 0; background: transparent; color: white;
      font-size: 25px; cursor: pointer; padding: 3px 7px;
    }
    .wai-disclaimer {
      padding: 8px 13px;
      background: #edf2e9;
      color: #536957;
      font-size: 10px;
      text-align: center;
    }
    .wai-messages {
      flex: 1; overflow-y: auto; padding: 14px;
      display: flex; flex-direction: column; gap: 11px;
      scroll-behavior: smooth;
    }
    .wai-message {
      max-width: 91%; padding: 11px 13px;
      border-radius: 13px; font-size: 13px;
      line-height: 1.55; overflow-wrap: anywhere;
      white-space: pre-wrap;
    }
    .wai-bot {
      align-self: flex-start; background: #edf1e8;
      border-bottom-left-radius: 4px;
    }
    .wai-user {
      align-self: flex-end; background: #183a2b;
      color: white; border-bottom-right-radius: 4px;
    }
    .wai-message a {
      color: #b52e2d; font-weight: 900;
      text-decoration: underline;
    }
    .wai-suggestions {
      display: flex; gap: 7px; flex-wrap: wrap;
      padding: 0 13px 10px;
    }
    .wai-suggestions button {
      border: 1px solid #cbd8c9; border-radius: 20px;
      background: white; color: #31523c;
      padding: 7px 10px; font-size: 10px;
      cursor: pointer;
    }
    .wai-suggestions button:hover {
      background: #e7efe3;
    }
    .wai-input-area {
      display: flex; gap: 8px; padding: 12px;
      border-top: 1px solid #e1e7dc;
      background: white;
    }
    .wai-input-area input {
      flex: 1; min-width: 0; height: 42px;
      border: 1px solid #d6dfd3; border-radius: 22px;
      padding: 0 14px; outline-color: #789a7d;
      font: 13px Nunito, sans-serif;
    }
    .wai-send {
      width: 43px; height: 43px; flex-shrink: 0;
      border: 0; border-radius: 50%;
      background: #183a2b; color: white;
      font-size: 18px; cursor: pointer;
    }
    .wai-send:hover { background: #b52e2d; }
    .wai-footer {
      padding: 8px 12px; text-align: center;
      font-size: 9px; color: #899487;
      background: white;
    }
    @media(max-width:500px) {
      #wensstt-ai-launcher { right: 15px; bottom: 15px; }
      #wensstt-ai-window {
        right: 10px; bottom: 91px;
        width: calc(100vw - 20px);
        height: min(590px, calc(100vh - 110px));
      }
    }
  `;

  const style = document.createElement('style');
  style.textContent = styles;
  document.head.appendChild(style);

  const launcher = document.createElement('button');
  launcher.id = 'wensstt-ai-launcher';
  launcher.type = 'button';
  launcher.setAttribute('aria-label', 'Open Wensstt AI');
  launcher.innerHTML = `<img src="${AVATAR}" alt="Wensstt AI elf">`;

  const panel = document.createElement('section');
  panel.id = 'wensstt-ai-window';
  panel.setAttribute('aria-label', 'Wensstt AI chat');

  panel.innerHTML = `
    <div class="wai-header">
      <img class="wai-avatar" src="${AVATAR}" alt="Wensstt AI">
      <div class="wai-heading">
        <strong>Wensstt AI</strong>
        <small>Free website assistant · No API</small>
      </div>
      <button class="wai-close" type="button" aria-label="Close chat">×</button>
    </div>

    <div class="wai-disclaimer">
      I answer using information published on this website.
    </div>

    <div class="wai-messages" id="waiMessages" aria-live="polite"></div>

    <div class="wai-suggestions">
      <button type="button">Show all farms</button>
      <button type="button">Most profitable farms</button>
      <button type="button">BBC setup guide</button>
      <button type="button">Compare farms</button>
    </div>

    <form class="wai-input-area" id="waiForm">
      <input id="waiInput" type="text"
        placeholder="Ask about Wensstt farms..."
        autocomplete="off" maxlength="500">
      <button class="wai-send" type="submit" aria-label="Send">➤</button>
    </form>

    <div class="wai-footer">
      Don't find your answer? Ask Wensstt staff on Discord.
    </div>
  `;

  document.body.append(launcher, panel);

  const messages = panel.querySelector('#waiMessages');
  const input = panel.querySelector('#waiInput');

  function addMessage(text, sender = 'bot', html = false) {
    const bubble = document.createElement('div');
    bubble.className = `wai-message wai-${sender}`;

    if (html) bubble.innerHTML = text;
    else bubble.textContent = text;

    messages.appendChild(bubble);
    messages.scrollTop = messages.scrollHeight;
  }

  function discordFallback() {
    return `I couldn't find a reliable answer to that in the information published on the Wensstt website.

I don't want to guess and give you incorrect information.

Please join our Discord and open a support ticket. The Wensstt staff can help you with this question.

<a href="${DISCORD}" target="_blank" rel="noopener noreferrer">JOIN WENSSTT DISCORD ↗</a>`;
  }

  function getFarms() {
    return Array.isArray(window.WENSSTT_FARMS)
      ? window.WENSSTT_FARMS
      : [];
  }

  function normalize(value) {
    return String(value || '')
      .toLowerCase()
      .replace(/[^a-z0-9$]+/g, ' ')
      .trim();
  }

  function tokens(value) {
    return normalize(value)
      .split(/\s+/)
      .filter(word => word.length > 2);
  }

  function farmText(farm) {
    return [
      farm.name,
      farm.category,
      farm.type,
      farm.description,
      farm.note,
      ...(farm.stats || []).flat(),
      ...(farm.versions || []).flatMap(v => Object.values(v)),
      ...(farm.faqs || []).flat(),
      ...(farm.scenarios || []).flat()
    ].join(' ');
  }

  function scoreFarm(question, farm) {
    const queryTokens = [...new Set(tokens(question))];
    const text = normalize(farmText(farm));
    const name = normalize(farm.name);

    let score = 0;

    for (const word of queryTokens) {
      if (name.includes(word)) score += 5;
      else if (text.includes(word)) score += 1;
    }

    if (name && normalize(question).includes(name)) {
      score += 15;
    }

    return score;
  }

  function farmDetails(farm) {
    const lines = [
      `${farm.name}`,
      farm.description || '',
      ...(farm.stats || []).map(([label, value]) =>
        `${label}: ${value}`
      ),
      ...(farm.versions || []).map(v =>
        `${v.name}: ${v.file}; dimensions: ${v.dimensions || 'not verified'}; blocks: ${v.blocks || 'not verified'}${v.author ? '; author: ' + v.author : ''}`
      ),
      ...(farm.faqs || []).map(([q, a]) => `${q}: ${a}`),
      ...(farm.scenarios || []).map(([q, a]) => `${q}: ${a}`),
      farm.note || ''
    ];

    return lines.filter(Boolean).join('\n');
  }

  function answerAllFarms() {
    const farms = getFarms();

    if (!farms.length) return null;

    return 'Here are the farms currently listed in the Wensstt build library:\n\n' +
      farms.map(f => `• ${f.name} — ${f.category} — ${f.versions?.length || 0} schematic version(s)`).join('\n');
  }

  function answerProfitQuestion() {
    const farms = getFarms();
    const matches = farms.filter(f =>
      /profit|revenue|earn|money|hour|daily/i.test(farmText(f))
    );

    if (!matches.length) return null;

    return 'Here are the published profit and revenue figures I found. These are website figures, not guaranteed live DonutSMP market prices:\n\n' +
      matches.map(f => {
        const stats = (f.stats || []).filter(([label, value]) =>
          /profit|revenue|output|rate|price/i.test(label + ' ' + value)
        );

        return `${f.name}\n${stats.map(([a, b]) => `• ${a}: ${b}`).join('\n')}`;
      }).join('\n\n');
  }

  function answerWebsiteSearch(question) {
    const farms = getFarms();
    const ranked = farms
      .map(farm => ({ farm, score: scoreFarm(question, farm) }))
      .sort((a, b) => b.score - a.score);

    if (ranked.length && ranked[0].score >= 2) {
      const best = ranked[0];
      const second = ranked[1];

      // If the user asks to compare and two farms are clearly mentioned,
      // return the information for both rather than guessing a winner.
      if (
        /compare|difference|versus|\bvs\b|between/i.test(question) &&
        second && second.score >= 3
      ) {
        return `Here is the information published for both farms:\n\n${farmDetails(best.farm)}\n\n--------------------\n\n${farmDetails(second.farm)}`;
      }

      return farmDetails(best.farm);
    }

    // Search the rest of the visible website: field notes, FAQ,
    // toolbox descriptions, About and community text.
    const pageText = document.querySelector('main')?.innerText || '';
    const pageTokens = [...new Set(tokens(question))];

    const lines = pageText.split('\n')
      .map(line => line.trim())
      .filter(line => line.length > 12);

    const hits = lines.map(line => ({
      line,
      score: pageTokens.reduce(
        (sum, word) => sum + (normalize(line).includes(word) ? 1 : 0),
        0
      )
    })).filter(item => item.score >= 2)
      .sort((a, b) => b.score - a.score)
      .slice(0, 6);

    if (hits.length) {
      return 'I found these relevant details on the Wensstt website:\n\n' +
        hits.map(hit => `• ${hit.line}`).join('\n');
    }

    return null;
  }

  function getAnswer(question) {
    const q = normalize(question);
    const farms = getFarms();

    if (!farms.length) {
      return 'The farm database has not loaded yet. Please refresh the page and try again.';
    }

    if (/^(hi|hello|hey|yo|sup|good morning|good evening)$/.test(q)) {
      return 'Hey! Welcome to Wensstt. 🎄 Ask me about farms, schematics, materials, production rates, setup instructions or website tools.';
    }

    if (/^(help|what can you do|how do i use you)$/.test(q)) {
      return 'I can search the Wensstt website for farm details, schematic versions, dimensions, block counts, production figures, FAQs and setup instructions. I can also show published farm profit figures. If the website does not contain the answer, I will direct you to our Discord staff.';
    }

    if (/show all farms|list farms|all farms|farm list/.test(q)) {
      return answerAllFarms();
    }

    // Approved training answer: DonutSMP current meta.
    if (/what(?:s| is) the meta right now|current meta|meta right now|donutsmp meta/.test(q)) {
      return `The DonutSMP meta is constantly changing because the economy depends on supply and demand.

Some methods players are currently discussing:

• Moss / Mossy Cobblestone: Passive farming with good scaling potential.
• Name Tag Crafters: A newer crafting strategy, but profitability depends heavily on market demand.
• Bone Block Farms: Useful for generating income and supplying moss farms.
• Sugarcane Farms: Can supply paper for Name Tag Crafters.
• Auction House Flipping: Buy undervalued items and resell them for profit.

There isn't one guaranteed best method right now. Always check /orders and market prices before investing.

Our recommendation: Don't blindly follow a meta. Find a farm with good profit margins and enough buyer demand.`;
    }

    // Approved playful response to the sexuality question.
    if (/^(are you gay| r u gay|u gay|are u gay)$/.test(q)) {
      return 'oh hell nah 💀';
    }

    // Approved support response for farm repair requests.
    if (/(?:fix|repair|help with|troubleshoot|not working|broken).{0,45}farm|farm.{0,45}(?:fix|repair|not working|broken)|farm issue|farm problem/.test(q)) {
      return 'Join the discord to get your farm fixed by our staffs.';
    }

    // Approved training answer: website creator.
    if (/who made (?:this|the) website|who created (?:this|the) website|website creator|who built (?:this|the) website|who developed (?:this|the) website/.test(q)) {
      return 'This website was made by Isolated. 🛠️\\n\\nThe creator\'s signature is also featured on the website!';
    }

    // Approved catchphrase for creator/person comparisons.
    if (/(?:wensstt|person|martin).*(?:\bor\b|versus|\bvs\b)|(?:\bor\b|versus|\bvs\b).*(?:wensstt|person|martin)|me or person or martin|who is better.*(?:wensstt|person|martin)/.test(q)) {
      return 'East or west, Wensstt is the best. 😎';
    }

    // Approved training answer: 100 Mod Moss Farm revenue.
    if (/how much does the (?:100 mod )?moss farm make|how much (?:money|does).*100 mod moss|100 mod moss farm (?:profit|revenue|earnings)|moss farm (?:profit|revenue) 100 mod/.test(q)) {
      return `The 100 Mod Wensstt Moss Farm makes:

• Hourly revenue: $48 million
• Daily revenue: $1.152 billion (24 hours)
• Production: 3.2 million moss per hour
• Selling price used: $15 per moss

That's $48M/hour in revenue, not guaranteed net profit. Actual earnings depend on market prices.`;
    }

    // Approved training answer: best farm on the Wensstt website.
    if (/^(what(?:s| is) the best farm|best farm|which farm is best|recommend a farm)$/.test(q)) {
      return `The best farm on the Wensstt website is the **Wensstt Nametag Crafter Farm**!

Why it's our top pick:

• Production: 650,000 nametags per hour.
• Calculated revenue: $65 million per hour at $100 per nametag.
• Storage: 4 hours.
• Inputs: 650,000 sugarcane and 72,000 iron per hour.
• Schematics: Full build and Mini build available.

It's a powerful crafting setup with impressive production capacity. Just remember that actual earnings depend on market prices and buyer demand.

Our pick: Wensstt Nametag Crafter. 🏷️`;
    }

    if (/most profitable|highest profit|best profit|profit ranking/.test(q)) {
      return answerProfitQuestion();
    }

    const answer = answerWebsiteSearch(question);

    return answer || discordFallback();
  }

  function sendQuestion(question) {
    const clean = question.trim();

    if (!clean) return;

    addMessage(clean, 'user');
    input.value = '';

    const answer = getAnswer(clean);

    addMessage(answer, 'bot', answer.includes('<a href='));
  }

  launcher.addEventListener('click', () => {
    panel.classList.toggle('open');

    if (panel.classList.contains('open')) {
      input.focus();

      if (!messages.children.length) {
        addMessage(
          'Hey! I’m Wensstt AI. 🎄 Ask me anything about the farms, schematics, production rates, setup guides or other information on this website. If I don’t know, I’ll point you to our Discord staff.'
        );
      }
    }
  });

  panel.querySelector('.wai-close').addEventListener('click', () => {
    panel.classList.remove('open');
  });

  panel.querySelector('#waiForm').addEventListener('submit', event => {
    event.preventDefault();
    sendQuestion(input.value);
  });

  panel.querySelectorAll('.wai-suggestions button').forEach(button => {
    button.addEventListener('click', () => {
      sendQuestion(button.textContent);
    });
  });

  document.addEventListener('keydown', event => {
    if (event.key === 'Escape') panel.classList.remove('open');
  });

  console.log('Wensstt AI loaded — free scripted assistant.');
})();
