(() => {
  // 1. Bilingual dictionary (RU / EN)
  const i18n = {
    ru: {
      'nav.highlights': 'Особенности',
      'nav.editions': 'Редакции',
      'nav.aetherhub': 'AetherHub',
      'nav.gallery': 'Эстетика',
      'nav.download': 'Скачать',
      'nav.cta': 'Скачать ISO',
      'hero.badge': 'Debian 13 (Trixie) | 2.0.0 — Quantum | Pure. Fast. Refined.',
      'hero.title1': 'Чистый Linux',
      'hero.title2': 'без лишнего шума',
      'hero.subtitle': 'Дистрибутив на базе Debian 13 (Trixie) в тёмной теме, с кастомным GRUB и Plymouth, редакциями GNOME, XFCE и i3 и центром управления AetherHub на Rust + GTK4.',
      'hero.downloadBtn': 'Выбрать редакцию',
      'hero.hubBtn': 'Изучить AetherHub',
      'hero.stat1': 'База Debian Trixie',
      'hero.stat3': 'AetherHub на Rust',
      'highlights.kicker': 'Архитектура и детали',
      'highlights.title': 'Собрано от загрузчика до рабочего стола',
      'highlights.desc': 'Конфиги, темы и утилиты вшиты напрямую в live squashfs-образ через live-build.',
      'feat1.title': 'Брендинг системы',
      'feat1.desc': 'Свой os-release, тема GRUB с автоопределением разрешения, Plymouth boot splash, иконки Papirus и оранжевые акценты.',
      'feat2.title': 'Драйверы ноутбуков из коробки',
      'feat2.desc': 'Прошивки Intel/Realtek/Atheros/Broadcom Wi-Fi & Bluetooth, звук Intel SOF/SST (alsa-ucm-conf), драйверы Intel/AMD/NVIDIA, TLP и thermald.',
      'feat3.title': 'Двуязычный старт (RU / EN)',
      'feat3.desc': 'Экран приветствия aetheros-welcome на двух языках, шпаргалка горячих клавиш для i3 и нативный Aether Installer с Material 3 Expressive.',
      'feat4.title': 'Автоматический CI и проверки',
      'feat4.desc': 'Сборка ISO через GitHub Actions, генерация SHA256SUMS, прямые образы до 1900 MiB без лишней разбивки и тестирование в QEMU + noVNC.',
      'editions.kicker': 'Окружения',
      'editions.title': 'Выбери окружение',
      'editions.desc': 'Одно ядро, шрифты Inter и JetBrains Mono, терминал Kitty и общие обои для GNOME, XFCE и i3.',
      'editions.gnomeSub': 'Современный + AetherHub',
      'editions.xfceSub': 'Лёгкий и классический',
      'editions.i3Sub': 'Тайлинг для скорости',
      'editions.packagesLabel': 'Ключевые компоненты:',
      'editions.selectBtn': 'Перейти к загрузке',
      'hub.kicker': 'Нативный GTK4 + Rust',
      'hub.desc': 'Системный центр управления без Electron. Переключай вкладки в макете ниже.',
      'hub.pOverview': 'Обзор',
      'hub.pPerf': 'Производительность',
      'hub.pServices': 'Службы',
      'hub.pNet': 'Сеть',
      'hub.pAppear': 'Оформление',
      'hub.pMaint': 'Обслуживание',
      'hub.pAbout': 'О программе',
      'gallery.kicker': 'Ассеты дистрибутива',
      'gallery.title': 'Обои, логотип и экран загрузки',
      'gallery.desc': 'Реальные файлы из образа системы (/usr/share/aetheros/branding). Нажми на любую карточку для полноэкранного просмотра.',
      'dl.kicker': 'Релиз 2.0.0 — Quantum',
      'dl.title': 'Скачать или собрать локально',
      'dl.desc': 'Образы до 1900 MiB публикуются единым файлом .iso. Проверяй контрольную сумму SHA256SUMS перед записью на флешку через Ventoy, Rufus или Balena Etcher.',
      'dl.githubBtn': 'Открыть Releases на GitHub',
      'dl.isoFile': 'Целевой образ:',
      'dl.verifyLabel': '1. Проверка SHA256',
      'dl.buildLabel': '2. Сборка ISO из исходников (Debian/WSL)',
      'dl.copy': 'Копировать',
      'creators.kicker': 'Команда',
      'creators.title': 'Создатели AetherOS',
      'footer.note': 'AetherOS является независимым проектом и не аффилирован с Debian.'
    },
    en: {
      'nav.highlights': 'Highlights',
      'nav.editions': 'Editions',
      'nav.aetherhub': 'AetherHub',
      'nav.gallery': 'Aesthetics',
      'nav.download': 'Download',
      'nav.cta': 'Download ISO',
      'hero.badge': 'Debian 13 (Trixie) | 2.0.0 — Quantum | Pure. Fast. Refined.',
      'hero.title1': 'Pure Linux',
      'hero.title2': 'without the noise',
      'hero.subtitle': 'A Debian 13 (Trixie) distribution with a dark theme, custom GRUB and Plymouth boot splash, GNOME, XFCE, and i3 editions, and the Rust + GTK4 AetherHub control center.',
      'hero.downloadBtn': 'Choose Edition',
      'hero.hubBtn': 'Explore AetherHub',
      'hero.stat1': 'Debian Trixie Base',
      'hero.stat3': 'Rust + GTK4 Hub',
      'highlights.kicker': 'Architecture & Details',
      'highlights.title': 'Configured from bootloader to desktop',
      'highlights.desc': 'Configs, themes, and helpers are built directly into the live squashfs root via live-build.',
      'feat1.title': 'System Branding',
      'feat1.desc': 'Branded os-release, custom GRUB theme with auto max resolution, Plymouth boot splash, Papirus icons, and orange accents.',
      'feat2.title': 'Laptop Hardware Ready',
      'feat2.desc': 'Pre-installed Intel/Realtek/Atheros/Broadcom Wi-Fi & Bluetooth firmware, Intel SOF/SST audio, Intel/AMD/NVIDIA drivers, TLP, and thermald.',
      'feat3.title': 'Bilingual Welcome (EN / RU)',
      'feat3.desc': 'EN/RU aetheros-welcome screen, first-login i3 keybinding cheatsheet, and AetherOS-themed native Material 3 Expressive Aether Installer.',
      'feat4.title': 'Automated CI & Testing',
      'feat4.desc': 'GitHub Actions ISO builds, SHA256SUMS verification, direct .iso downloads under 1,900 MiB, and live QEMU + noVNC testing.',
      'editions.kicker': 'Environments',
      'editions.title': 'Pick an environment',
      'editions.desc': 'Same kernel, Inter and JetBrains Mono fonts, Kitty terminal, and wallpaper set across GNOME, XFCE, and i3.',
      'editions.gnomeSub': 'Modern + AetherHub',
      'editions.xfceSub': 'Lightweight & Classic',
      'editions.i3Sub': 'Tiling for Speed',
      'editions.packagesLabel': 'Key components:',
      'editions.selectBtn': 'Go to Download',
      'hub.kicker': 'Native GTK4 + Rust',
      'hub.desc': 'Native system control center without Electron. Switch tabs in the preview below.',
      'hub.pOverview': 'Overview',
      'hub.pPerf': 'Performance',
      'hub.pServices': 'Services',
      'hub.pNet': 'Network',
      'hub.pAppear': 'Appearance',
      'hub.pMaint': 'Maintenance',
      'hub.pAbout': 'About',
      'gallery.kicker': 'Distro Assets',
      'gallery.title': 'Wallpapers, emblem & boot splash',
      'gallery.desc': 'Actual assets shipped inside /usr/share/aetheros/branding. Click any card for full-screen preview.',
      'dl.kicker': 'Release 2.0.0 — Quantum',
      'dl.title': 'Download or build locally',
      'dl.desc': 'Images under 1,900 MiB ship as a single .iso file. Verify SHA256SUMS before flashing with Ventoy, Rufus, or Balena Etcher.',
      'dl.githubBtn': 'Open GitHub Releases',
      'dl.isoFile': 'Target image:',
      'dl.verifyLabel': '1. Verify SHA256',
      'dl.buildLabel': '2. Build ISO locally (Debian/WSL)',
      'dl.copy': 'Copy',
      'creators.kicker': 'Team',
      'creators.title': 'Creators of AetherOS',
      'footer.note': 'AetherOS is an independent project and is not affiliated with Debian.'
    }
  };

  let currentLang = 'ru';

  const applyLanguage = (lang) => {
    currentLang = lang;
    document.documentElement.lang = lang;
    document.querySelectorAll('[data-i18n]').forEach((el) => {
      const key = el.getAttribute('data-i18n');
      if (i18n[lang][key]) el.textContent = i18n[lang][key];
    });
    document.querySelectorAll('.lang-pill').forEach((pill) => {
      pill.classList.toggle('active', pill.dataset.lang === lang);
    });
    renderEdition(activeEdition);
    renderHubPage(activeHubPage);
  };

  document.getElementById('langToggle').addEventListener('click', () => {
    applyLanguage(currentLang === 'ru' ? 'en' : 'ru');
  });

  // 2. Navbar & Scroll Progress
  const navbar = document.getElementById('navbar');
  const scrollProgress = document.getElementById('scrollProgress');
  window.addEventListener('scroll', () => {
    const y = window.scrollY;
    navbar.classList.toggle('scrolled', y > 24);
    const max = document.documentElement.scrollHeight - window.innerHeight;
    scrollProgress.style.width = max > 0 ? `${(y / max) * 100}%` : '0%';
  }, { passive: true });

  // Mobile burger
  const burgerBtn = document.getElementById('burgerBtn');
  const navLinks = document.getElementById('navLinks');
  burgerBtn.addEventListener('click', () => navLinks.classList.toggle('open'));
  navLinks.querySelectorAll('a').forEach((a) =>
    a.addEventListener('click', () => navLinks.classList.remove('open'))
  );

  // 3. Scroll Reveal
  const revealObs = new IntersectionObserver(
    (entries) => {
      entries.forEach((entry) => {
        if (!entry.isIntersecting) return;
        const delay = Number(entry.target.dataset.delay || 0);
        setTimeout(() => entry.target.classList.add('visible'), delay);
        revealObs.unobserve(entry.target);
      });
    },
    { threshold: 0.12 }
  );
  document.querySelectorAll('.reveal').forEach((el) => revealObs.observe(el));

  // 4. Starfield Canvas
  const canvas = document.getElementById('starfield');
  const ctx = canvas.getContext('2d');
  let stars = [];
  const initStars = () => {
    canvas.width = window.innerWidth;
    canvas.height = window.innerHeight;
    const count = Math.min(90, Math.floor((canvas.width * canvas.height) / 18000));
    stars = Array.from({ length: count }, () => ({
      x: Math.random() * canvas.width,
      y: Math.random() * canvas.height,
      r: Math.random() * 1.4 + 0.3,
      a: Math.random() * 0.55 + 0.15,
      v: Math.random() * 0.12 + 0.03
    }));
  };
  const drawStars = () => {
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    for (const s of stars) {
      s.y -= s.v;
      if (s.y < 0) { s.y = canvas.height; s.x = Math.random() * canvas.width; }
      ctx.fillStyle = `rgba(244, 242, 241, ${s.a})`;
      ctx.beginPath();
      ctx.arc(s.x, s.y, s.r, 0, Math.PI * 2);
      ctx.fill();
    }
    requestAnimationFrame(drawStars);
  };
  initStars();
  drawStars();
  window.addEventListener('resize', initStars);

  // 5. Hero Terminal Fastfetch Switcher
  const termData = {
    gnome: { pkgs: '1142 (dpkg)', wm: 'Mutter (GNOME + Blur My Shell)' },
    xfce: { pkgs: '986 (dpkg)', wm: 'Xfwm4 (XFCE 4.20)' },
    i3: { pkgs: '864 (dpkg)', wm: 'i3wm (kilib1k tiling config)' }
  };
  document.querySelectorAll('.term-de').forEach((btn) => {
    btn.addEventListener('click', () => {
      document.querySelectorAll('.term-de').forEach((b) => b.classList.remove('active'));
      btn.classList.add('active');
      const d = termData[btn.dataset.termDe];
      document.getElementById('ffPkgs').textContent = d.pkgs;
      document.getElementById('ffWm').textContent = d.wm;
    });
  });

  // 6. Desktop Editions Interactive Switcher
  const editions = {
    gnome: {
      title: 'AetherOS GNOME',
      iso: 'AetherOS-2.0.0-amd64-GNOME.iso',
      wallpaper: 'assets/gnome-legacy-screenshot.jpg',
      packages: ['gnome-core', 'gdm3', 'nautilus', 'gnome-tweaks', 'aetherhub', 'kitty', 'papirus-icon-theme'],
      desc: {
        ru: 'Современный рабочий стол с тёмной темой по умолчанию, расширениями AppIndicator, Dash2Dock Lite и Blur My Shell. Включает нативный центр управления AetherHub на GTK4 + Rust.',
        en: 'Modern GNOME desktop with default dark styling, AppIndicator, Dash2Dock Lite, and Blur My Shell extensions. Ships with the native Rust + GTK4 AetherHub control center.'
      },
      chrome: '',
      legacyNote: {
        ru: 'Старый скриншот, обои и брендинг обновлены',
        en: 'Legacy screenshot, wallpapers & branding updated'
      }
    },
    i3: {
      title: 'AetherOS i3',
      iso: 'AetherOS-2.0.0-amd64-i3.iso',
      wallpaper: 'assets/i3-legacy-screenshot.jpg',
      packages: ['i3', 'i3status', 'i3lock', 'rofi', 'picom', 'feh', 'flameshot', 'kitty'],
      desc: {
        ru: 'Тайлинговый оконный менеджер с кастомным конфигом kilib1k, палитрой img2, композитором picom, лаунчером rofi и шпаргалкой горячих клавиш при первом входе.',
        en: 'Tiling window manager edition featuring a custom kilib1k config, img2 color palette, picom compositor, rofi launcher, and a first-login keybinding cheatsheet.'
      },
      chrome: '',
      legacyNote: {
        ru: 'Старый скриншот, ASCII-лого в fastfetch обновлено',
        en: 'Legacy screenshot, fastfetch ASCII logo updated'
      }
    }
  };

  let activeEdition = 'gnome';

  const renderEdition = (key) => {
    activeEdition = key;
    const ed = editions[key];
    document.getElementById('deWallpaper').src = ed.wallpaper;
    const legacyBadge = ed.legacyNote
      ? `<div class="de-legacy-note">${ed.legacyNote[currentLang]}</div>`
      : '';
    document.getElementById('deChrome').innerHTML = `${ed.chrome || ''}${legacyBadge}`;
    document.getElementById('deIsoName').textContent = ed.iso;
    document.getElementById('edTitle').textContent = ed.title;
    document.getElementById('edDesc').textContent = ed.desc[currentLang];
    document.getElementById('edPackages').innerHTML = ed.packages.map((p) => `<span>${p}</span>`).join('');
  };

  document.querySelectorAll('.edition-tab').forEach((tab) => {
    tab.addEventListener('click', () => {
      document.querySelectorAll('.edition-tab').forEach((t) => {
        t.classList.remove('active');
        t.setAttribute('aria-selected', 'false');
      });
      tab.classList.add('active');
      tab.setAttribute('aria-selected', 'true');
      renderEdition(tab.dataset.edition);
    });
  });

  // 7. AetherHub Interactive GTK4 Simulator
  let activeHubPage = 'overview';
  const hubState = {
    governor: 'schedutil',
    swappiness: 15,
    zram: true,
    bluetooth: true,
    cups: false,
    thermald: true,
    wallpaper: 'img1.jpg'
  };

  const renderHubPage = (page) => {
    activeHubPage = page;
    const container = document.getElementById('hubContent');
    const isRu = currentLang === 'ru';

    if (page === 'overview') {
      container.innerHTML = `
        <div class="hub-page-head">
          <h3>${isRu ? 'Обзор системы' : 'System Overview'}</h3>
          <p>${isRu ? 'AetherOS GNU/Linux 2.0.0 — Quantum (live-build squashfs)' : 'AetherOS GNU/Linux 2.0.0 — Quantum (live-build squashfs)'}</p>
        </div>
        <div class="hub-cards">
          <div class="hub-card"><div class="hub-card-label">OS</div><div class="hub-card-val">AetherOS 2.0.0 (Trixie)</div></div>
          <div class="hub-card"><div class="hub-card-label">Kernel</div><div class="hub-card-val">6.12.x-amd64</div></div>
          <div class="hub-card"><div class="hub-card-label">CPU Governor</div><div class="hub-card-val">${hubState.governor}</div></div>
          <div class="hub-card"><div class="hub-card-label">ZRAM Swap</div><div class="hub-card-val">${hubState.zram ? 'Active (zramswap)' : 'Disabled'}</div></div>
        </div>`;
    } else if (page === 'performance') {
      container.innerHTML = `
        <div class="hub-page-head">
          <h3>${isRu ? 'Производительность и память' : 'Performance & Memory'}</h3>
          <p>${isRu ? 'Управление частотой CPU, swappiness и ZRAM через aetheros-tune' : 'CPU governor, vm.swappiness, and ZRAM controls via aetheros-tune'}</p>
        </div>
        <div class="hub-control-row">
          <div><strong>CPU Governor</strong><div class="hub-card-label">${isRu ? 'Применяется мгновенно' : 'Applies immediately'}</div></div>
          <div class="hub-pills">
            ${['performance', 'schedutil', 'powersave'].map((g) => `<button class="hub-pill ${hubState.governor === g ? 'active' : ''}" data-gov="${g}">${g}</button>`).join('')}
          </div>
        </div>
        <div class="hub-control-row">
          <div><strong>vm.swappiness</strong><div class="hub-card-label">${isRu ? 'Текущее значение' : 'Current value'}: <span id="swapVal">${hubState.swappiness}</span></div></div>
          <input type="range" min="1" max="100" value="${hubState.swappiness}" class="hub-range" id="swapSlider" />
        </div>
        <div class="hub-control-row">
          <div><strong>zramswap.service</strong><div class="hub-card-label">${isRu ? 'Сжатый swap в RAM' : 'Compressed in-RAM swap'}</div></div>
          <button class="hub-switch ${hubState.zram ? 'on' : ''}" data-toggle="zram" aria-label="Toggle ZRAM"></button>
        </div>`;
    } else if (page === 'services') {
      container.innerHTML = `
        <div class="hub-page-head">
          <h3>${isRu ? 'Фоновые службы' : 'Background Services'}</h3>
          <p>${isRu ? 'Безопасное управление systemd-сервисами' : 'Validated systemd service toggles'}</p>
        </div>
        ${[
          ['bluetooth', 'Bluetooth (bluez)', isRu ? 'Беспроводные устройства и аудио' : 'Wireless peripherals & audio'],
          ['cups', 'CUPS Printing', isRu ? 'Служба печати' : 'Printer spooler service'],
          ['thermald', 'thermald', isRu ? 'Термоконтроль Intel CPU' : 'Intel CPU thermal daemon']
        ].map(([k, title, sub]) => `
          <div class="hub-control-row">
            <div><strong>${title}</strong><div class="hub-card-label">${sub}</div></div>
            <button class="hub-switch ${hubState[k] ? 'on' : ''}" data-toggle="${k}" aria-label="Toggle ${title}"></button>
          </div>`).join('')}`;
    } else if (page === 'network') {
      container.innerHTML = `
        <div class="hub-page-head">
          <h3>${isRu ? 'Сеть и диагностика' : 'Network & Diagnostics'}</h3>
          <p>${isRu ? 'Встроенная поддержка Intel Wireless-AC, Realtek, Atheros и Broadcom' : 'Built-in firmware for Intel Wireless-AC, Realtek, Atheros, and Broadcom'}</p>
        </div>
        <div class="hub-cards">
          <div class="hub-card"><div class="hub-card-label">Interface</div><div class="hub-card-val">wlan0 (UP)</div></div>
          <div class="hub-card"><div class="hub-card-label">Stack</div><div class="hub-card-val">NetworkManager + wpa_supplicant</div></div>
          <div class="hub-card"><div class="hub-card-label">DNS</div><div class="hub-card-val">1.1.1.1 / systemd-resolved</div></div>
          <div class="hub-card"><div class="hub-card-label">RFKill</div><div class="hub-card-val">Unblocked</div></div>
        </div>`;
    } else if (page === 'appearance') {
      container.innerHTML = `
        <div class="hub-page-head">
          <h3>${isRu ? 'Оформление' : 'Appearance'}</h3>
          <p>${isRu ? 'Выбор обоев из /usr/share/aetheros/branding/' : 'Wallpapers from /usr/share/aetheros/branding/'}</p>
        </div>
        <div class="hub-pills">
          ${['img1.jpg', 'img2.png', 'img3.jpg', 'img4.jpg'].map((w) => `<button class="hub-pill ${hubState.wallpaper === w ? 'active' : ''}" data-wall="${w}">${w}</button>`).join('')}
        </div>
        <img src="assets/${hubState.wallpaper}" alt="Selected wallpaper" style="height:190px;width:100%;object-fit:cover;border-radius:12px;border:1px solid #2b3444;" />`;
    } else if (page === 'maintenance') {
      container.innerHTML = `
        <div class="hub-page-head">
          <h3>${isRu ? 'Обслуживание системы' : 'System Maintenance'}</h3>
          <p>${isRu ? 'Быстрые команды через валидированный хелпер aetheros-tune' : 'Safe maintenance actions via aetheros-tune'}</p>
        </div>
        <div class="hub-cards">
          <div class="hub-card"><div class="hub-card-label">APT Cache</div><div class="hub-card-val">apt clean && autoremove</div></div>
          <div class="hub-card"><div class="hub-card-label">Journalctl</div><div class="hub-card-val">--vacuum-time=7d</div></div>
        </div>`;
    } else {
      container.innerHTML = `
        <div class="hub-page-head">
          <h3>AetherHub v0.4.0</h3>
          <p>${isRu ? 'Нативный центр управления системой для AetherOS на Rust и GTK4.' : 'Native Rust + GTK4 system control center for AetherOS.'}</p>
        </div>
        <div class="hub-cards">
          <div class="hub-card"><div class="hub-card-label">Crate</div><div class="hub-card-val">gtk4 v0.9 (v4_10)</div></div>
          <div class="hub-card"><div class="hub-card-label">Maintainers</div><div class="hub-card-val">LineXin &amp; kilib1k</div></div>
        </div>`;
    }

    container.querySelectorAll('[data-gov]').forEach((b) =>
      b.addEventListener('click', () => { hubState.governor = b.dataset.gov; renderHubPage('performance'); })
    );
    container.querySelectorAll('[data-wall]').forEach((b) =>
      b.addEventListener('click', () => { hubState.wallpaper = b.dataset.wall; renderHubPage('appearance'); })
    );
    container.querySelectorAll('[data-toggle]').forEach((b) =>
      b.addEventListener('click', () => {
        const k = b.dataset.toggle;
        hubState[k] = !hubState[k];
        renderHubPage(activeHubPage);
      })
    );
    const slider = container.querySelector('#swapSlider');
    if (slider) {
      slider.addEventListener('input', (e) => {
        hubState.swappiness = e.target.value;
        document.getElementById('swapVal').textContent = e.target.value;
      });
    }
  };

  document.querySelectorAll('.hub-nav-item').forEach((btn) => {
    btn.addEventListener('click', () => {
      document.querySelectorAll('.hub-nav-item').forEach((b) => b.classList.remove('active'));
      btn.classList.add('active');
      renderHubPage(btn.dataset.hubPage);
    });
  });

  // 8. Gallery Lightbox
  const lightbox = document.getElementById('lightbox');
  const lightboxImg = document.getElementById('lightboxImg');
  const lightboxCaption = document.getElementById('lightboxCaption');

  document.querySelectorAll('.gallery-card').forEach((card) => {
    card.addEventListener('click', () => {
      lightboxImg.src = card.dataset.src;
      lightboxCaption.textContent = card.dataset.title;
      lightbox.classList.add('open');
      lightbox.setAttribute('aria-hidden', 'false');
    });
  });

  const closeLightbox = () => {
    lightbox.classList.remove('open');
    lightbox.setAttribute('aria-hidden', 'true');
  };
  document.getElementById('lightboxClose').addEventListener('click', closeLightbox);
  lightbox.addEventListener('click', (e) => { if (e.target === lightbox) closeLightbox(); });
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') closeLightbox(); });

  // 9. Download Edition Pills & Copy Buttons
  document.querySelectorAll('.dl-pill').forEach((pill) => {
    pill.addEventListener('click', () => {
      document.querySelectorAll('.dl-pill').forEach((p) => p.classList.remove('active'));
      pill.classList.add('active');
      const ed = pill.dataset.dlEd;
      document.getElementById('dlFilename').textContent = `AetherOS-2.0.0-amd64-${ed}.iso`;
      document.getElementById('cmdBuild').textContent = `bash scripts/build.sh ${ed.toLowerCase()}`;
    });
  });

  const toast = document.getElementById('toast');
  let toastTimer;
  const showToast = (msg) => {
    toast.textContent = msg;
    toast.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toast.classList.remove('show'), 2200);
  };

  document.querySelectorAll('.copy-btn').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const target = document.getElementById(btn.dataset.copyTarget);
      try {
        await navigator.clipboard.writeText(target.textContent.trim());
        showToast(currentLang === 'ru' ? 'Скопировано в буфер обмена' : 'Copied to clipboard');
      } catch {
        showToast(target.textContent.trim());
      }
    });
  });

  // Initial render
  applyLanguage('ru');
})();
