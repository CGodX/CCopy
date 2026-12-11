(() => {
  // 1. 主界面 / 设置页截图切换
  const tabs = document.querySelectorAll('.preview-tab');
  const images = {
    main: document.getElementById('preview-main'),
    settings: document.getElementById('preview-settings'),
  };

  tabs.forEach((tab) => {
    tab.addEventListener('click', () => {
      const target = tab.getAttribute('data-preview');
      tabs.forEach((t) => {
        const active = t === tab;
        t.classList.toggle('is-active', active);
        t.setAttribute('aria-selected', String(active));
      });
      Object.entries(images).forEach(([key, img]) => {
        if (img) {
          img.classList.toggle('is-active', key === target);
        }
      });
    });
  });

  // 2. 动态拉取最新 Release 下载直链（优先 Gitee，降级 GitHub）
  const GITEE_LATEST = 'https://gitee.com/api/v5/repos/ccgod/CCopy/releases/latest';
  const GITHUB_LATEST = 'https://api.github.com/repos/CGodX/CCopy/releases/latest';

  function applyReleaseAssets(data, source) {
    if (!data || !data.tag_name) return false;
    const tag = data.tag_name.startsWith('v') ? data.tag_name : `v${data.tag_name}`;

    const heroVersion = document.getElementById('hero-version');
    const latestTag = document.getElementById('latest-tag');
    if (heroVersion) heroVersion.textContent = `最新版本 ${tag}`;
    if (latestTag) latestTag.textContent = tag;

    const assets = Array.isArray(data.assets) ? data.assets : [];
    const winAsset = assets.find((a) => a.name && a.name.endsWith('-setup.exe'));
    const macAsset = assets.find((a) => a.name && a.name.endsWith('.dmg'));

    const winBtnId = source === 'gitee' ? 'dl-win-gitee' : 'dl-win-github';
    const macBtnId = source === 'gitee' ? 'dl-mac-gitee' : 'dl-mac-github';

    if (winAsset && winAsset.browser_download_url) {
      const btn = document.getElementById(winBtnId);
      if (btn) btn.href = winAsset.browser_download_url;
      if (source === 'gitee') {
        const heroBtn = document.getElementById('hero-download-btn');
        if (heroBtn) {
          heroBtn.href = winAsset.browser_download_url;
          heroBtn.setAttribute('target', '_blank');
          heroBtn.setAttribute('rel', 'noopener');
        }
      }
    }
    if (macAsset && macAsset.browser_download_url) {
      const btn = document.getElementById(macBtnId);
      if (btn) btn.href = macAsset.browser_download_url;
    }
    return true;
  }

  fetch(GITEE_LATEST)
    .then((r) => (r.ok ? r.json() : null))
    .then((data) => applyReleaseAssets(data, 'gitee'))
    .catch(() => false);

  fetch(GITHUB_LATEST, { headers: { Accept: 'application/vnd.github+json' } })
    .then((r) => (r.ok ? r.json() : null))
    .then((data) => applyReleaseAssets(data, 'github'))
    .catch(() => false);
})();
