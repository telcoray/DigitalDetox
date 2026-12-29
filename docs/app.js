(() => {
  const STRINGS = {
    en: {
      nav_features: "Features",
      nav_screenshots: "Screenshots",
      nav_sync: "Sync & Android",
      nav_download: "Download",
      hero_pill: "Windows 10/11 · Android 11+ · MIT",
      hero_title: "Lock your screen until the timer runs out.",
      hero_subtitle:
        "A small app for Windows and Android. Covers every monitor, runs Pomodoro cycles, and syncs across your devices on the same Wi-Fi. Uses about 5 MB of RAM and needs no account.",
      hero_cta_download: "Download",
      hero_cta_github: "Source code",
      stat_ram: "RAM usage",
      stat_exe: "Single executable",
      stat_cloud: "Accounts or telemetry",
      stat_license: "Open source",
      preview_title: "Time to Disconnect",
      breath_in: "Breathe in (2 s)",
      breath_out: "Breathe out (3 s)",
      breath_pause: "Pause (4 s)",
      preview_quote: "Look out the window and rest your eyes.",
      features_title: "What it does",
      features_sub: "Everything runs locally on your devices.",
      f1_title: "Screen lock",
      f1_body:
        "Pick 1 to 999 minutes or a preset. Covers every monitor, hides the taskbar, blocks Alt+Tab and the Windows key, dims the screen and unlocks when time is up.",
      f2_title: "Pomodoro",
      f2_body:
        "Work with the PC free, get a 1-minute warning in the corner, then the screen locks for the break. Presets for 15/3, 25/5 and 50/10, or custom times. Can start on its own each day, and the focus time pauses by itself when none of your devices is in use.",
      f3_title: "Scheduled locks",
      f3_body:
        "Set up to 4 recurring locks on chosen weekdays (with a 1-minute warning to start early or skip). There's also an optional 10-minute break reminder after 90 minutes of continuous use on a PC, or 45 on a phone or tablet (time in a navigation app doesn't count).",
      f4_title: "Breathing circle",
      f4_body:
        "The lock screen has a circle paced to Buteyko reduced breathing (2 s in, 3 s out, 4 s pause). After a few minutes of idle time the screen goes black and the monitor turns off.",
      f5_title: "Local Wi-Fi Sync",
      f5_body:
        "Pair your desktop, laptop, phone and tablet once with a 6-digit code so locks and Pomodoros run together, or pair a Partner, Child or Friend on the same Wi-Fi to suggest or start breaks. Leaving home Wi-Fi releases a remote Pomodoro on your phone automatically.",
      f6_title: "Emergency exit",
      f6_body:
        "Press Ctrl+Shift+X three times on Windows, or tap the timer 5 times and hold 30 seconds on Android. Limited to 7 exits a day across paired devices. Phone calls always work.",
      shots_title: "Screenshots",
      shots_sub: "Sits in the Windows system tray when closed.",
      shot_lock: "Lock screen",
      shot_detox: "Detox",
      shot_pomodoro: "Pomodoro",
      shot_schedule: "Schedule",
      shot_sync: "Sync",
      shot_lock_cap: "Lock screen with the breathing circle, countdown, progress bar and unlock time.",
      shot_detox_cap: "Pick a duration or preset and see when the screen will unlock.",
      shot_pomodoro_cap: "Pomodoro timer with presets, custom times, pause/resume and daily autostart.",
      shot_schedule_cap: "Up to 4 scheduled locks on chosen weekdays, plus the break reminder.",
      shot_sync_cap: "Paired devices on your local network and whether they're online.",
      sync_eyebrow: "Windows + Android",
      sync_title: "Lock your PC and phone together",
      sync_body:
        "Locking the PC doesn't help much if you pick up your phone instead. Pair your Windows PC, laptop, Android phone and tablet once on the same Wi-Fi so breaks lock all of them at once, or pair family and friends with roles (Partner, Child, Friend) to suggest or enforce a detox.",
      sync_li1: "Works only on your local network, with no account or server",
      sync_li2: "SPAKE2 pairing and HMAC-SHA256 signed state messages",
      sync_li3: "Android adds morning locks and an optional daily strict window",
      sync_li4: "English and Italian, matching your system language",
      android_eyebrow: "Android only",
      android_title: "Phone-specific options",
      android_sub: "Extra locks that only make sense on a phone.",
      a1_title: "Wait in the morning",
      a1_body:
        "On the first unlock of the day (after 05:00), the phone locks immediately for 15, 30, 45 or 60 minutes, on that phone only. With 15 or 30 minutes there is no emergency exit.",
      a2_title: "2-hour strict window",
      a2_body:
        "If you like, pick 2 consecutive hours between 08:00 and 18:00 with emergency exit turned off completely. At other times, exiting takes 5 taps on the timer and a 30-second hold. Calls always work.",
      a3_title: "Daily Pomodoro with \"From\" time",
      a3_body:
        "Starts on the first unlock after a chosen time (e.g. 08:00) on chosen weekdays. Checking the phone earlier in the morning doesn't trigger it, and it stays on the phone only.",
      dl_title: "Download",
      dl_sub: "Free, MIT licensed, no admin rights needed.",
      dl_rec: "Recommended",
      dl_win_installer: "Windows Installer",
      dl_win_installer_desc: "Per-user setup with Start menu shortcut, optional autostart and clean uninstall. Windows 10/11 x64.",
      dl_btn_installer: "Download Installer (.exe)",
      dl_win_zip: "Windows Portable",
      dl_win_zip_desc: "Single ~12 MB executable in a zip archive. Unzip anywhere and run, with nothing to install.",
      dl_btn_zip: "Download Portable (.zip)",
      dl_android: "Android APK",
      dl_android_desc: "ARM64 APK with Detox, Pomodoro, Schedule, Wait in the morning and LAN Sync. No Play Services.",
      dl_btn_apk: "Download APK (arm64)",
      dl_winget_label: "Or install via winget:",
      copy: "Copy",
      copied: "Copied!",
      dl_note:
        "Windows files are not code-signed yet, so SmartScreen may warn on first run (click More info → Run anyway). On Android 13+, the app walks you through enabling restricted accessibility settings for sideloaded APKs.",
      footer_releases: "Releases",
      footer_issues: "Issues",
    },
    it: {
      nav_features: "Funzionalità",
      nav_screenshots: "Schermate",
      nav_sync: "Sync e Android",
      nav_download: "Download",
      hero_pill: "Windows 10/11 · Android 11+ · MIT",
      hero_title: "Blocca lo schermo finché non scade il timer.",
      hero_subtitle:
        "Una piccola app per Windows e Android. Copre tutti i monitor, gestisce i cicli Pomodoro e si sincronizza tra i tuoi dispositivi sulla stessa rete Wi-Fi. Usa circa 5 MB di RAM e non richiede account.",
      hero_cta_download: "Scarica",
      hero_cta_github: "Codice sorgente",
      stat_ram: "Uso di RAM",
      stat_exe: "Singolo eseguibile",
      stat_cloud: "Account o telemetria",
      stat_license: "Open source",
      preview_title: "Tempo di staccare",
      breath_in: "Inspira (2 s)",
      breath_out: "Espira (3 s)",
      breath_pause: "Pausa (4 s)",
      preview_quote: "Guarda fuori dalla finestra e riposa gli occhi.",
      features_title: "Cosa fa",
      features_sub: "Tutto gira in locale sui tuoi dispositivi.",
      f1_title: "Blocco schermo",
      f1_body:
        "Scegli da 1 a 999 minuti o un preset. Copre tutti i monitor, nasconde la barra, blocca Alt+Tab e il tasto Windows, attenua lo schermo e si sblocca alla fine.",
      f2_title: "Pomodoro",
      f2_body:
        "Lavori col PC libero, ricevi un avviso 1 minuto prima nell'angolo e poi lo schermo si blocca per la pausa. Preset 15/3, 25/5 e 50/10 o tempi a scelta. Può partire da solo ogni giorno e il tempo si ferma da solo quando nessuno dei tuoi dispositivi è in uso.",
      f3_title: "Orari fissi",
      f3_body:
        "Imposta fino a 4 blocchi ricorrenti nei giorni che vuoi (con 1 minuto di preavviso per avviare subito o saltare). C'è anche un promemoria opzionale di 10 minuti dopo 90 minuti di uso continuato al PC, o 45 su telefono e tablet (il tempo nel navigatore non conta).",
      f4_title: "Guida alla respirazione",
      f4_body:
        "Sulla schermata di blocco un cerchio segue il ritmo della respirazione ridotta Buteyko (2 s inspira, 3 s espira, 4 s pausa). Dopo qualche minuto di inattività lo schermo diventa nero e si spegne.",
      f5_title: "Sync su Wi-Fi locale",
      f5_body:
        "Abbina PC, portatile, telefono e tablet con un codice a 6 cifre così blocchi e Pomodoro partono insieme, oppure abbina Partner, Figlio o Amico sullo stesso Wi-Fi per suggerire o avviare pause. Uscendo dal Wi-Fi di casa, il telefono si sgancia da solo dal Pomodoro del PC.",
      f6_title: "Uscita di emergenza",
      f6_body:
        "Premi Ctrl+Shift+X tre volte su Windows, oppure tocca 5 volte il timer e tieni premuto 30 secondi su Android. Limite di 7 uscite al giorno tra i dispositivi abbinati. Le chiamate funzionano sempre.",
      shots_title: "Schermate",
      shots_sub: "Quando la chiudi resta nella barra delle applicazioni di Windows.",
      shot_lock: "Schermata di blocco",
      shot_detox: "Detox",
      shot_pomodoro: "Pomodoro",
      shot_schedule: "Orari",
      shot_sync: "Sync",
      shot_lock_cap: "Schermata di blocco con cerchio di respirazione, conto alla rovescia, barra e orario di sblocco.",
      shot_detox_cap: "Scegli la durata o un preset e vedi subito a che ora si sblocca.",
      shot_pomodoro_cap: "Timer Pomodoro con preset, tempi personalizzati, pausa/riprendi e avvio giornaliero.",
      shot_schedule_cap: "Fino a 4 blocchi programmati nei giorni scelti, più il promemoria per la pausa.",
      shot_sync_cap: "Dispositivi abbinati sulla rete locale e stato online/offline.",
      sync_eyebrow: "Windows + Android",
      sync_title: "Blocca PC e telefono insieme",
      sync_body:
        "Bloccare il PC serve a poco se poi prendi in mano il telefono. Abbina PC Windows, portatile, telefono e tablet Android sulla stessa rete Wi-Fi così le pause li bloccano tutti insieme, oppure abbina familiari e amici con ruoli (Partner, Figlio, Amico) per suggerire o avviare un detox.",
      sync_li1: "Funziona solo sulla tua rete locale, senza account né server",
      sync_li2: "Abbinamento SPAKE2 e messaggi firmati con HMAC-SHA256",
      sync_li3: "Su Android ci sono anche il blocco mattutino e una fascia rigida giornaliera facoltativa",
      sync_li4: "Italiano e inglese in automatico in base alla lingua di sistema",
      android_eyebrow: "Solo su Android",
      android_title: "Opzioni pensate per il telefono",
      android_sub: "Qualche blocco in più che ha senso solo sul telefono.",
      a1_title: "Aspetta al mattino",
      a1_body:
        "Al primo sblocco del giorno (dalle 05:00), il telefono si blocca subito per 15, 30, 45 o 60 minuti, solo sul telefono. Con 15 o 30 minuti non c'è uscita di emergenza.",
      a2_title: "Fascia rigida di 2 ore",
      a2_body:
        "Se vuoi, scegli 2 ore consecutive tra le 08:00 e le 18:00 in cui l'uscita di emergenza è disattivata del tutto. Negli altri orari servono 5 tocchi sul timer e 30 secondi di pressione. Le chiamate funzionano sempre.",
      a3_title: "Pomodoro giornaliero con orario \"Dalle\"",
      a3_body:
        "Parte al primo sblocco dopo l'orario scelto (es. 08:00) nei giorni impostati. Usare il telefono prima non lo fa partire, e resta solo sul telefono.",
      dl_title: "Download",
      dl_sub: "Gratuito, licenza MIT, nessun permesso di amministratore.",
      dl_rec: "Consigliato",
      dl_win_installer: "Installer Windows",
      dl_win_installer_desc: "Installazione per utente con collegamento Start, avvio automatico opzionale e disinstallazione pulita. Windows 10/11 x64.",
      dl_btn_installer: "Scarica Installer (.exe)",
      dl_win_zip: "Windows Portatile",
      dl_win_zip_desc: "Singolo eseguibile da ~12 MB in archivio zip. Estrai dove vuoi e avvia, senza nulla da installare.",
      dl_btn_zip: "Scarica Portatile (.zip)",
      dl_android: "APK Android",
      dl_android_desc: "APK ARM64 con Detox, Pomodoro, Orari, Aspetta al mattino e Sync LAN. Senza Play Services.",
      dl_btn_apk: "Scarica APK (arm64)",
      dl_winget_label: "Oppure installa con winget:",
      copy: "Copia",
      copied: "Copiato!",
      dl_note:
        "Gli eseguibili Windows non sono ancora firmati digitalmente, quindi SmartScreen può mostrare un avviso al primo avvio (clicca Ulteriori informazioni → Esegui comunque). Su Android 13+, l'app ti guida passo passo ad abilitare le impostazioni con restrizioni per l'accessibilità.",
      footer_releases: "Release",
      footer_issues: "Segnalazioni",
    },
  };

  const SHOTS = {
    lock: { src: "assets/screenshots/lock-screen.png?v=2", capKey: "shot_lock_cap" },
    detox: { src: "assets/screenshots/main-window.png?v=2", capKey: "shot_detox_cap" },
    pomodoro: { src: "assets/screenshots/pomodoro.png?v=2", capKey: "shot_pomodoro_cap" },
    schedule: { src: "assets/screenshots/schedule.png?v=2", capKey: "shot_schedule_cap" },
    sync: { src: "assets/screenshots/sync.png?v=2", capKey: "shot_sync_cap" },
  };

  let lang = localStorage.getItem("dd_lang") || (navigator.language && navigator.language.toLowerCase().startsWith("it") ? "it" : "en");
  let activeShot = "lock";

  function applyLang(next) {
    lang = next === "it" ? "it" : "en";
    localStorage.setItem("dd_lang", lang);
    document.documentElement.lang = lang;
    const dict = STRINGS[lang];
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const key = el.getAttribute("data-i18n");
      if (dict[key]) el.textContent = dict[key];
    });
    document.querySelectorAll(".lang-switch button").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.lang === lang);
    });
    updateShot(activeShot);
  }

  function updateShot(key) {
    activeShot = key;
    const shot = SHOTS[key];
    const img = document.getElementById("shot-image");
    const cap = document.getElementById("shot-caption");
    img.src = shot.src;
    cap.textContent = STRINGS[lang][shot.capKey];
    document.querySelectorAll(".shot-tab").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.shot === key);
    });
  }

  document.querySelectorAll(".lang-switch button").forEach((btn) => {
    btn.addEventListener("click", () => applyLang(btn.dataset.lang));
  });

  document.querySelectorAll(".shot-tab").forEach((btn) => {
    btn.addEventListener("click", () => updateShot(btn.dataset.shot));
  });

  // Keep breathing text in sync with the 9 s CSS cycle (2s in, 3s out, 4s pause)
  const breathEl = document.getElementById("breath-label");
  const startTime = performance.now();
  setInterval(() => {
    const t = ((performance.now() - startTime) % 9000) / 1000;
    const key = t < 2 ? "breath_in" : t < 5 ? "breath_out" : "breath_pause";
    breathEl.textContent = STRINGS[lang][key];
  }, 200);

  // Copy winget command
  const copyBtn = document.getElementById("copy-winget");
  copyBtn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(document.getElementById("winget-cmd").textContent);
      copyBtn.textContent = STRINGS[lang].copied;
      setTimeout(() => (copyBtn.textContent = STRINGS[lang].copy), 1800);
    } catch (_) {}
  });

  // Fetch latest GitHub release assets so download buttons stay up to date automatically
  fetch("https://api.github.com/repos/telcoray/DigitalDetox/releases/latest")
    .then((r) => (r.ok ? r.json() : null))
    .then((rel) => {
      if (!rel || !rel.tag_name) return;
      document.getElementById("version-badge").textContent = rel.tag_name;
      const assets = rel.assets || [];
      const installer = assets.find((a) => a.name.endsWith(".exe"));
      const zip = assets.find((a) => a.name.endsWith(".zip"));
      const apk = assets.find((a) => a.name.endsWith(".apk"));
      if (installer) document.getElementById("dl-installer").href = installer.browser_download_url;
      if (zip) document.getElementById("dl-zip").href = zip.browser_download_url;
      if (apk) document.getElementById("dl-apk").href = apk.browser_download_url;
    })
    .catch(() => {});

  applyLang(lang);
})();
