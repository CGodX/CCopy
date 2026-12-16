(() => {
  const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  // =========================================================
  // 1. 全屏 WebGL2 流体光场 + 交互视差着色器
  // =========================================================
  (function initWebGL() {
    const canvas = document.getElementById('webgl-canvas');
    if (!canvas) return;
    const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'low-power' });
    if (!gl) return;

    const vsSource = `#version 300 es
      in vec2 a_pos;
      out vec2 v_uv;
      void main() {
        v_uv = a_pos * 0.5 + 0.5;
        gl_Position = vec4(a_pos, 0.0, 1.0);
      }`;

    const fsSource = `#version 300 es
      precision highp float;
      in vec2 v_uv;
      out vec4 outColor;
      uniform float u_time;
      uniform vec2 u_res;
      uniform vec2 u_mouse;
      uniform float u_scroll;

      float hash(vec2 p) {
        return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123);
      }

      float noise(vec2 p) {
        vec2 i = floor(p);
        vec2 f = fract(p);
        vec2 u = f * f * (3.0 - 2.0 * f);
        return mix(
          mix(hash(i + vec2(0.0, 0.0)), hash(i + vec2(1.0, 0.0)), u.x),
          mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x),
          u.y
        );
      }

      float fbm(vec2 p) {
        float v = 0.0;
        float a = 0.5;
        mat2 rot = mat2(0.8, 0.6, -0.6, 0.8);
        for (int i = 0; i < 4; i++) {
          v += a * noise(p);
          p = rot * p * 2.02;
          a *= 0.5;
        }
        return v;
      }

      void main() {
        vec2 aspect = vec2(u_res.x / max(u_res.y, 1.0), 1.0);
        vec2 p = (v_uv - 0.5) * aspect;
        vec2 m = (u_mouse - 0.5) * aspect;

        float t = u_time * 0.14;
        vec2 q = vec2(
          fbm(p * 1.4 + vec2(t, u_scroll * 0.6)),
          fbm(p * 1.4 + vec2(5.2, -t * 0.8))
        );
        float f = fbm(p * 1.8 + 1.6 * q + vec2(0.0, t * 0.5));

        float distMouse = length(p - m);
        float mouseGlow = exp(-distMouse * 2.6) * 0.28;

        vec3 base = vec3(0.024, 0.028, 0.048);
        vec3 sapphire = vec3(0.0, 0.42, 0.98);
        vec3 cyan = vec3(0.28, 0.76, 0.98);
        vec3 violet = vec3(0.20, 0.16, 0.68);

        vec3 col = base;
        col = mix(col, violet * 0.42, smoothstep(0.25, 0.85, f));
        col = mix(col, sapphire * 0.48, smoothstep(0.45, 0.95, q.x));
        col += cyan * mouseGlow * (0.4 + 0.6 * f);

        // 微弱星点网格
        vec2 grid = fract(v_uv * vec2(48.0, 28.0)) - 0.5;
        float star = smoothstep(0.04, 0.0, length(grid)) * 0.04;
        col += vec3(0.5, 0.75, 1.0) * star;

        // 暗角聚焦
        float vig = 1.0 - smoothstep(0.45, 1.35, length(p));
        col *= mix(0.65, 1.0, vig);

        outColor = vec4(col, 1.0);
      }`;

    function compile(type, src) {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) return null;
      return s;
    }

    const vs = compile(gl.VERTEX_SHADER, vsSource);
    const fs = compile(gl.FRAGMENT_SHADER, fsSource);
    if (!vs || !fs) return;

    const prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return;

    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);

    const loc = gl.getAttribLocation(prog, 'a_pos');
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);

    const uTime = gl.getUniformLocation(prog, 'u_time');
    const uRes = gl.getUniformLocation(prog, 'u_res');
    const uMouse = gl.getUniformLocation(prog, 'u_mouse');
    const uScroll = gl.getUniformLocation(prog, 'u_scroll');

    let targetMouse = [0.5, 0.5];
    let curMouse = [0.5, 0.5];

    window.addEventListener('pointermove', (e) => {
      targetMouse[0] = e.clientX / Math.max(window.innerWidth, 1);
      targetMouse[1] = 1.0 - e.clientY / Math.max(window.innerHeight, 1);
    }, { passive: true });

    function resize() {
      const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
      canvas.width = Math.floor(window.innerWidth * dpr);
      canvas.height = Math.floor(window.innerHeight * dpr);
      gl.viewport(0, 0, canvas.width, canvas.height);
    }
    resize();
    window.addEventListener('resize', resize);

    const start = performance.now();
    function frame(now) {
      curMouse[0] += (targetMouse[0] - curMouse[0]) * 0.06;
      curMouse[1] += (targetMouse[1] - curMouse[1]) * 0.06;

      const maxScroll = Math.max(document.documentElement.scrollHeight - window.innerHeight, 1);
      const scrollNorm = window.scrollY / maxScroll;

      gl.useProgram(prog);
      gl.uniform1f(uTime, reducedMotion ? 0.0 : (now - start) * 0.001);
      gl.uniform2f(uRes, canvas.width, canvas.height);
      gl.uniform2f(uMouse, curMouse[0], curMouse[1]);
      gl.uniform1f(uScroll, scrollNorm);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

      if (!reducedMotion) {
        requestAnimationFrame(frame);
      }
    }
    requestAnimationFrame(frame);
  })();

  // =========================================================
  // 2. 顶部滚动进度条 + 导航状态 + Reveal 动画
  // =========================================================
  const progressEl = document.getElementById('scroll-progress');
  const topbar = document.getElementById('topbar');

  function updateScrollUI() {
    const maxScroll = Math.max(document.documentElement.scrollHeight - window.innerHeight, 1);
    const ratio = Math.min(Math.max(window.scrollY / maxScroll, 0), 1);
    if (progressEl) progressEl.style.transform = `scaleX(${ratio})`;
    if (topbar) topbar.classList.toggle('is-scrolled', window.scrollY > 24);
  }
  window.addEventListener('scroll', updateScrollUI, { passive: true });
  updateScrollUI();

  if (!reducedMotion && 'IntersectionObserver' in window) {
    const io = new IntersectionObserver((entries) => {
      entries.forEach((entry) => {
        if (entry.isIntersecting) {
          entry.target.classList.add('is-visible');
          io.unobserve(entry.target);
        }
      });
    }, { threshold: 0.12 });
    document.querySelectorAll('.reveal').forEach((el) => io.observe(el));
  } else {
    document.querySelectorAll('.reveal').forEach((el) => el.classList.add('is-visible'));
  }

  // =========================================================
  // 3. Hero 3D 视窗倾斜 + 聚光灯卡片跟踪 + 磁性按钮
  // =========================================================
  const stageTilt = document.getElementById('stage-tilt');
  const windowSheen = document.getElementById('window-sheen');
  if (stageTilt && !reducedMotion) {
    stageTilt.addEventListener('pointermove', (e) => {
      const rect = stageTilt.getBoundingClientRect();
      const x = (e.clientX - rect.left) / rect.width;
      const y = (e.clientY - rect.top) / rect.height;
      const rotY = (x - 0.5) * 14;
      const rotX = (0.5 - y) * 10;
      stageTilt.style.transform = `rotateX(${rotX.toFixed(2)}deg) rotateY(${rotY.toFixed(2)}deg)`;
      if (windowSheen) {
        windowSheen.style.setProperty('--sx', `${(x * 100).toFixed(1)}%`);
        windowSheen.style.setProperty('--sy', `${(y * 100).toFixed(1)}%`);
      }
    });
    stageTilt.addEventListener('pointerleave', () => {
      stageTilt.style.transform = 'rotateX(0deg) rotateY(0deg)';
    });
  }

  document.querySelectorAll('.spotlight-card').forEach((card) => {
    card.addEventListener('pointermove', (e) => {
      const r = card.getBoundingClientRect();
      card.style.setProperty('--mx', `${e.clientX - r.left}px`);
      card.style.setProperty('--my', `${e.clientY - r.top}px`);
    });
  });

  if (!reducedMotion) {
    document.querySelectorAll('.magnetic').forEach((btn) => {
      btn.addEventListener('pointermove', (e) => {
        const r = btn.getBoundingClientRect();
        const dx = (e.clientX - (r.left + r.width / 2)) * 0.14;
        const dy = (e.clientY - (r.top + r.height / 2)) * 0.14;
        btn.style.transform = `translate(${dx.toFixed(1)}px, ${dy.toFixed(1)}px)`;
      });
      btn.addEventListener('pointerleave', () => {
        btn.style.transform = 'translate(0px, 0px)';
      });
    });
  }

  // =========================================================
  // 4. 主界面 / 设置页截图切换
  // =========================================================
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
        if (img) img.classList.toggle('is-active', key === target);
      });
    });
  });

  // =========================================================
  // 5. 在线交互模拟器（Alt+V 键盘流体验）
  // =========================================================
  const tr = (key, vars) => (window.CCOPY_I18N ? window.CCOPY_I18N.t(key, vars) : key);

  function getDemoItems() {
    return [
      { id: 1, cat: 'text', tag: 'Rust', text: 'storage.upsert_synced_item(&cli_item)?;', note: tr('pg.item1Note') },
      { id: 2, cat: 'image', tag: tr('pg.tagImage'), text: tr('pg.item2Text'), note: tr('pg.item2Note') },
      { id: 3, cat: 'text', tag: '', text: 'https://dav.jianguoyun.com/dav/CCopy', note: tr('pg.item3Note') },
      { id: 4, cat: 'files', tag: tr('pg.tagFile'), text: 'CCopy_0.5.0_x64-setup.exe', note: '' },
      { id: 5, cat: 'text', tag: '', text: 'cargo packager --release --formats nsis', note: '' },
    ];
  }

  let demoCat = 'all';
  let demoQuery = '';
  let demoSelIdx = 0;

  const listEl = document.getElementById('demo-list');
  const searchEl = document.getElementById('demo-search');
  const pastedEl = document.getElementById('demo-pasted-output');
  const toastEl = document.getElementById('demo-paste-toast');
  const panelEl = document.getElementById('demo-ccopy-panel');
  const summonBtn = document.getElementById('demo-summon-btn');

  function getFilteredItems() {
    const q = demoQuery.trim().toLowerCase();
    return getDemoItems().filter((item) => {
      const catOk = demoCat === 'all'
        || (demoCat === 'marked' && item.note !== '')
        || item.cat === demoCat;
      if (!catOk) return false;
      if (!q) return true;
      return item.text.toLowerCase().includes(q) || item.note.toLowerCase().includes(q);
    }).sort((a, b) => {
      if (!q) return 0;
      const aNote = a.note.toLowerCase().includes(q) ? 0 : 1;
      const bNote = b.note.toLowerCase().includes(q) ? 0 : 1;
      return aNote - bNote;
    });
  }

  function pasteDemoItem(item) {
    if (!item || !pastedEl || !toastEl) return;
    pastedEl.textContent = item.text;
    toastEl.textContent = tr('pg.toastPasted', {
      note: item.note ? `[${item.note}] ` : '',
      text: item.text,
    });
  }

  function renderDemoList() {
    if (!listEl) return;
    const rows = getFilteredItems();
    if (demoSelIdx >= rows.length) demoSelIdx = Math.max(rows.length - 1, 0);

    listEl.innerHTML = '';
    if (rows.length === 0) {
      const empty = document.createElement('div');
      empty.style.cssText = 'padding: 36px 0; text-align:center; color:#71717a; font-size:13px;';
      empty.textContent = tr('pg.empty');
      listEl.appendChild(empty);
      return;
    }

    rows.forEach((item, idx) => {
      const row = document.createElement('div');
      row.className = `ccopy-row${idx === demoSelIdx ? ' is-selected' : ''}`;
      const top = document.createElement('div');
      top.className = 'ccopy-row-top';
      if (item.tag) {
        const tag = document.createElement('span');
        tag.className = 'ccopy-tag';
        tag.textContent = item.tag;
        top.appendChild(tag);
      }
      const txt = document.createElement('span');
      txt.className = 'ccopy-row-text';
      txt.textContent = item.text;
      top.appendChild(txt);
      row.appendChild(top);

      if (item.note) {
        const note = document.createElement('div');
        note.className = 'ccopy-row-note';
        note.textContent = `${tr('pg.notePrefix')}${item.note}`;
        row.appendChild(note);
      }

      row.addEventListener('click', () => {
        demoSelIdx = idx;
        renderDemoList();
        pasteDemoItem(item);
      });
      listEl.appendChild(row);
    });
  }

  document.querySelectorAll('#demo-cats .cat-pill').forEach((btn) => {
    btn.addEventListener('click', () => {
      demoCat = btn.getAttribute('data-cat') || 'all';
      demoSelIdx = 0;
      document.querySelectorAll('#demo-cats .cat-pill').forEach((b) => {
        b.classList.toggle('is-active', b === btn);
      });
      renderDemoList();
    });
  });

  if (searchEl) {
    searchEl.addEventListener('input', () => {
      demoQuery = searchEl.value;
      demoSelIdx = 0;
      renderDemoList();
    });
    searchEl.addEventListener('keydown', (e) => {
      const rows = getFilteredItems();
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        if (rows.length > 0) demoSelIdx = (demoSelIdx + 1) % rows.length;
        renderDemoList();
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        if (rows.length > 0) demoSelIdx = (demoSelIdx - 1 + rows.length) % rows.length;
        renderDemoList();
      } else if (e.key === 'Enter') {
        e.preventDefault();
        pasteDemoItem(rows[demoSelIdx]);
      }
    });
  }

  function pingDemoPanel() {
    if (!panelEl) return;
    panelEl.classList.add('is-pinged');
    if (searchEl) searchEl.focus();
    setTimeout(() => panelEl.classList.remove('is-pinged'), 900);
  }

  if (summonBtn) {
    summonBtn.addEventListener('click', pingDemoPanel);
  }
  window.addEventListener('keydown', (e) => {
    if (e.altKey && e.key.toLowerCase() === 'v') {
      e.preventDefault();
      document.getElementById('playground')?.scrollIntoView({ behavior: 'smooth', block: 'center' });
      pingDemoPanel();
    }
  });
  renderDemoList();
  if (window.CCOPY_I18N) {
    window.CCOPY_I18N.onChange(() => {
      renderDemoList();
    });
  }

  // =========================================================
  // 6. 复制编译命令 & 动态拉取最新 Release
  // =========================================================
  const copyBtn = document.getElementById('copy-cmd-btn');
  const buildCmd = document.getElementById('build-cmd');
  if (copyBtn && buildCmd) {
    copyBtn.addEventListener('click', () => {
      navigator.clipboard?.writeText(buildCmd.textContent || '').then(() => {
        copyBtn.textContent = tr('dl.copied');
        setTimeout(() => { copyBtn.textContent = tr('dl.copyCmd'); }, 1600);
      }).catch(() => {});
    });
  }

  // 与 README 徽章使用同一统计源。单个指标不可用时保留链接和占位符。
  document.querySelectorAll('[data-stat]').forEach(async (el) => {
    try {
      const response = await fetch(`https://img.shields.io/github/${el.dataset.stat}.json`);
      if (!response.ok) return;
      const { message } = await response.json();
      if (/^\d[\d,.]*[kmb]?$/i.test(message)) el.textContent = message;
    } catch {
      el.title = '统计暂时不可用，点击前往 GitHub 查看';
    }
  });

  const GITEE_LATEST = 'https://gitee.com/api/v5/repos/ccgod/CCopy/releases/latest';
  const GITHUB_LATEST = 'https://api.github.com/repos/CGodX/CCopy/releases/latest';

  function applyReleaseAssets(data, source) {
    if (!data || !data.tag_name) return false;
    const tag = data.tag_name.startsWith('v') ? data.tag_name : `v${data.tag_name}`;

    // 镜像可能稍晚更新，版本以 GitHub 为准。
    if (source === 'github') {
      if (window.CCOPY_I18N) {
        window.CCOPY_I18N.setReleaseTag(tag);
      } else {
        const heroVersion = document.getElementById('hero-version');
        const latestTag = document.getElementById('latest-tag');
        if (heroVersion) heroVersion.textContent = tag;
        if (latestTag) latestTag.textContent = tag;
      }
    }

    const assets = Array.isArray(data.assets) ? data.assets : [];
    const winAsset = assets.find((a) => a.name && a.name.endsWith('-setup.exe'));
    const macAsset = assets.find((a) => a.name && a.name.endsWith('.dmg'));

    const winBtnId = source === 'gitee' ? 'dl-win-gitee' : 'dl-win-github';
    const macBtnId = source === 'gitee' ? 'dl-mac-gitee' : 'dl-mac-github';

    if (winAsset && winAsset.browser_download_url) {
      const btn = document.getElementById(winBtnId);
      if (btn) btn.href = winAsset.browser_download_url;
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
