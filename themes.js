
(() => {
  const KEY = 'wensstt-theme';
  const themes = ['default', 'christmas', 'night'];

  function applyTheme(theme) {
    if (!themes.includes(theme)) theme = 'default';

    document.documentElement.dataset.theme = theme;
    document.documentElement.style.colorScheme =
      theme === 'night' ? 'dark' : 'light';

    const picker = document.getElementById('themeSelect');
    if (picker) picker.value = theme;

    const meta = document.querySelector('meta[name="theme-color"]');
    if (meta) {
      meta.content = theme === 'night' ? '#090d18' :
        theme === 'default' ? '#6da653' : '#183a2b';
    }

    try {
      localStorage.setItem(KEY, theme);
    } catch {}

    window.dispatchEvent(new CustomEvent('wensstt:themechange', {
      detail: { theme }
    }));
  }

  function init() {
    let saved = 'default';

    try {
      saved = localStorage.getItem(KEY) || 'default';
    } catch {}

    applyTheme(saved);

    document.getElementById('themeSelect')
      ?.addEventListener('change', event => {
        applyTheme(event.target.value);
      });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init, { once: true });
  } else {
    init();
  }
})();
