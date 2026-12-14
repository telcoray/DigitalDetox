(() => {
  const STRINGS = {
    en: {
      nav_features: "Features",
      nav_screenshots: "Screenshots",
      nav_sync: "Sync & Android",
      nav_download: "Download",
      hero_pill: "Windows 10/11 · Android 11+ · MIT",
      hero_title: "Lock your screen, so you actually take that break.",
      hero_subtitle:
        "A calm, lightweight app for Windows and Android that covers all your monitors, runs Pomodoro cycles, and syncs across your devices on your local network — with no account, no cloud, and ~5 MB of memory.",
      hero_cta_download: "Download free",
      hero_cta_github: "View source on GitHub",
      stat_ram: "RAM usage",
      stat_exe: "Single executable",
      stat_cloud: "Accounts or telemetry",
      stat_license: "Open source",
      preview_title: "Time to Disconnect",
      breath_in: "Breathe in… (2 s)",
      breath_out: "Breathe out… (3 s)",
      breath_pause: "Pause… (4 s)",
      preview_quote: "Take a deep breath. Relax your shoulders.",
      features_title: "Designed to keep a commitment, calmly",
      features_sub: "No gamification, no accounts, no bloat. Just the tools you need to step away from the screen.",
      f1_title: "Full-screen Detox",
      f1_body:
        "Pick 1 to 999 minutes or a quick preset. Every monitor is covered, system shortcuts and taskbars are hidden, the screen dims gradually and wakes back up when time is up.",
      f2_title: "Pomodoro cycles",
      f2_body:
        "Work freely, get a 1-minute corner warning, then lock automatically for your break. Choose 15/3, 25/5, 50/10 or custom rounds, and optionally start automatically each day.",
      f3_title: "Set times & 90-min break",
      f3_body:
        "Schedule up to 4 recurring detoxes on chosen weekdays (with a 1-minute countdown to start now or skip), plus an optional gentle break offer after 90 minutes without a pause.",
      f4_title: "Breathing guide",
      f4_body:
        "A steady visual circle on the lock screen guides Buteyko reduced breathing (2 s in, 3 s out, 4 s pause) before the display gently fades to black and powers off.",
      f5_title: "Local-network Sync",
      f5_body:
        "Pair your desktop, laptop, phone and tablet once with a 6-digit SPAKE2 code. Sessions and Pomodoro breaks lock all paired devices together — even across clock drift — with HMAC-signed LAN messages.",
      f6_title: "Emergency exit, with real friction",
      f6_body:
        "Press Ctrl+Shift+X three times on Windows (or 5 taps + 30-second hold on Android), capped to 7 exits a day across paired devices. Phone calls always remain reachable; exiting only unlocks that device.",
      shots_title: "Clean, quiet interface",
      shots_sub: "Lives quietly in your system tray on Windows and uses ~5 MB of RAM via Slint's software renderer.",
      shot_lock: "Lock screen",
      shot_detox: "Detox",
      shot_pomodoro: "Pomodoro",
      shot_schedule: "Schedule",
      shot_sync: "Sync",
      shot_lock_cap: "Full-screen lock with breathing guide, countdown, progress bar and automatic screen dimming.",
      shot_detox_cap: "Pick a duration or preset, see right away when your screen will unlock, and start.",
      shot_pomodoro_cap: "Focused work rounds, customizable breaks with quick presets, pause/resume and daily autostart.",
      shot_schedule_cap: "Recurring detoxes at set times on chosen weekdays, with a 1-minute countdown and 90-minute break reminder.",
      shot_sync_cap: "Pair devices on the same Wi-Fi with a 6-digit code and see which ones are online.",
      sync_eyebrow: "Windows + Android",
      sync_title: "One break across all your screens",
      sync_body:
        "Stepping away from your PC only to pick up your phone defeats the break. Pair your Windows PC, laptop, Android phone and tablet once over Wi-Fi: starting a detox or Pomodoro on one locks them all at the same instant.",
      sync_li1: "Zero cloud servers or accounts: works strictly on your local network",
      sync_li2: "Encrypted pairing (SPAKE2) and HMAC-SHA256 signed state updates",
      sync_li3: "Android includes exclusive phone habits like \"Wait in the morning\" and a daily strict no-exit window",
      sync_li4: "Automatic English & Italian UI following your system language",
      android_eyebrow: "Exclusive to Android",
      android_title: "Extra features built specifically for your phone",
      android_sub: "Phones are harder to put down than PCs — the Android app includes dedicated habits and stricter rules.",
      a1_title: "Wait in the morning",
      a1_body:
        "The first time you unlock your phone each day (after 05:00), it locks right away for 15, 30, 45 or 60 minutes — on the phone only. Choosing 15 or 30 minutes has no emergency exit at all, so you get up first.",
      a2_title: "Strict window & real friction",
      a2_body:
        "Pick a daily 2-hour window (between 08:00 and 18:00) where emergency exit is completely disabled. Outside it, exiting requires 5 taps on the timer plus a 30-second hold, capped across your paired devices. Phone calls always stay reachable.",
      a3_title: "Phone-only daily Pomodoro",
      a3_body:
        "Start a Pomodoro automatically on chosen weekdays after a chosen \"From\" time (e.g. 08:00) — quick checks earlier in the morning don't count, and it stays on the phone without locking your PC.",
      dl_title: "Download Digital Detox",
      dl_sub: "Free, open source (MIT), no administrator rights required.",
      dl_rec: "Recommended",
      dl_win_installer: "Windows Installer",
      dl_win_installer_desc: "Per-user setup with Start menu shortcut, optional autostart and clean uninstall. Windows 10/11 x64.",
      dl_btn_installer: "Download Installer (.exe)",
      dl_win_zip: "Windows Portable",
      dl_win_zip_desc: "Single ~12 MB executable in a zip archive. Unzip anywhere and run — nothing to install.",
      dl_btn_zip: "Download Portable (.zip)",
      dl_android: "Android APK",
      dl_android_desc: "ARM64 APK with Detox, Pomodoro, Schedule, Wait in the morning and LAN Sync. No Play Services.",
      dl_btn_apk: "Download APK (arm64)",
      dl_winget_label: "Or install via winget:",
      copy: "Copy",
      copied: "Copied!",
      dl_note:
        "Windows files are currently unsigned, so SmartScreen may show a warning on first launch (click More info → Run anyway). On Android 13+, the app guides you step by step through enabling restricted accessibility settings for sideloaded APKs.",
      footer_releases: "Releases",
      footer_issues: "Issues",
    },
    it: {
      nav_features: "Funzionalità",
      nav_screenshots: "Schermate",
      nav_sync: "Sync e Android",
      nav_download: "Download",
      hero_pill: "Windows 10/11 · Android 11+ · MIT",
      hero_title: "Blocca lo schermo, così fai davvero quella pausa.",
      hero_subtitle:
        "Un'app leggera e silenziosa per Windows e Android che copre tutti i monitor, gestisce i cicli Pomodoro e sincronizza i tuoi dispositivi sulla rete locale — senza account, senza cloud e con ~5 MB di RAM.",
      hero_cta_download: "Scarica gratis",
      hero_cta_github: "Codice su GitHub",
      stat_ram: "Uso di RAM",
      stat_exe: "Singolo eseguibile",
      stat_cloud: "Account o telemetria",
      stat_license: "Open source",
      preview_title: "Tempo di staccare",
      breath_in: "Inspira… (2 s)",
      breath_out: "Espira… (3 s)",
      breath_pause: "Pausa… (4 s)",
      preview_quote: "Fai un respiro profondo. Rilassa le spalle.",
      features_title: "Pensata per mantenere un impegno, con calma",
      features_sub: "Niente gamification, niente account, niente fronzoli. Solo ciò che serve per staccare dallo schermo.",
      f1_title: "Detox a tutto schermo",
      f1_body:
        "Scegli da 1 a 999 minuti o un preset rapido. Copre tutti i monitor, blocca le scorciatoie di sistema e nasconde la barra, attenua lo schermo e si sblocca da solo allo scadere.",
      f2_title: "Cicli Pomodoro",
      f2_body:
        "Lavora libero, ricevi un avviso 1 minuto prima e poi lo schermo si blocca per la pausa. Scegli 15/3, 25/5, 50/10 o tempi personalizzati, anche con avvio automatico giornaliero.",
      f3_title: "Orari fissi e pausa dopo 90 min",
      f3_body:
        "Imposta fino a 4 detox ricorrenti nei giorni scelti (con preavviso di 1 minuto per avviare ora o saltare) e attiva il promemoria pausa dopo 90 minuti al PC senza interruzioni.",
      f4_title: "Guida alla respirazione",
      f4_body:
        "Un cerchio dal ritmo regolare sulla schermata di blocco guida la respirazione ridotta Buteyko (2 s inspira, 3 s espira, 4 s pausa) prima che lo schermo si spenga dolcemente.",
      f5_title: "Sync sulla rete locale",
      f5_body:
        "Abbina PC, portatile, telefono e tablet una volta sola con un codice a 6 cifre (SPAKE2). Detox e pause Pomodoro bloccano tutti i dispositivi insieme, con messaggi firmati HMAC solo in LAN.",
      f6_title: "Uscita di emergenza con vero attrito",
      f6_body:
        "Premi Ctrl+Shift+X tre volte su Windows (o 5 tocchi sul timer + 30 s di pressione su Android), con un limite condiviso di 7 uscite al giorno tra i dispositivi abbinati. Le chiamate restano sempre raggiungibili.",
      shots_title: "Interfaccia pulita e discreta",
      shots_sub: "Vive nella system tray di Windows e consuma ~5 MB di RAM grazie al renderer software di Slint.",
      shot_lock: "Schermata di blocco",
      shot_detox: "Detox",
      shot_pomodoro: "Pomodoro",
      shot_schedule: "Orari",
      shot_sync: "Sync",
      shot_lock_cap: "Blocco a tutto schermo con guida alla respirazione, conto alla rovescia, barra di avanzamento e spegnimento graduale.",
      shot_detox_cap: "Scegli durata o preset, vedi subito l'orario di sblocco e avvia.",
      shot_pomodoro_cap: "Cicli di concentrazione, pause personalizzabili con preset rapidi, pausa/riprendi e avvio giornaliero.",
      shot_schedule_cap: "Detox ricorrenti a orari fissi nei giorni scelti, con preavviso di 1 minuto e promemoria pausa dopo 90 min.",
      shot_sync_cap: "Abbina i dispositivi sullo stesso Wi-Fi con un codice a 6 cifre e vedi quali sono online.",
      sync_eyebrow: "Windows + Android",
      sync_title: "Una sola pausa su tutti i tuoi schermi",
      sync_body:
        "Alzarsi dal PC per prendere in mano il telefono vanifica la pausa. Abbina PC Windows, portatile, telefono e tablet Android una sola volta in Wi-Fi: avviare un detox o un Pomodoro su uno li blocca tutti nello stesso istante.",
      sync_li1: "Zero server cloud o account: funziona esclusivamente sulla tua rete locale",
      sync_li2: "Abbinamento cifrato (SPAKE2) e aggiornamenti firmati con HMAC-SHA256",
      sync_li3: "Su Android include funzioni esclusive come \"Aspetta al mattino\" e una fascia rigida giornaliera senza uscita di emergenza",
      sync_li4: "Interfaccia automatica in Italiano e Inglese in base alla lingua del sistema",
      android_eyebrow: "Esclusive Android",
      android_title: "Funzionalità pensate apposta per il telefono",
      android_sub: "Mettere giù il telefono è più difficile del PC: l'app Android aggiunge abitudini dedicate e regole più rigide.",
      a1_title: "Aspetta al mattino",
      a1_body:
        "Al primo sblocco del telefono ogni giorno (dalle 05:00), si blocca subito per 15, 30, 45 o 60 minuti, solo sul telefono. Scegliendo 15 o 30 minuti non c'è alcuna uscita di emergenza: così ti alzi prima dal letto.",
      a2_title: "Fascia rigida e vero attrito",
      a2_body:
        "Scegli una fascia quotidiana di 2 ore (tra le 08:00 e le 18:00) in cui l'uscita di emergenza è completamente disattivata. Fuori dalla fascia richiede 5 tocchi sul timer e 30 secondi di pressione continua, con limite giornaliero condiviso. Le chiamate restano sempre possibili.",
      a3_title: "Pomodoro giornaliero solo su telefono",
      a3_body:
        "Avvia un Pomodoro in automatico nei giorni scelti al primo sblocco dopo l'orario \"Dalle\" (es. 08:00): usare il telefono prima non conta, e resta solo sul telefono senza bloccare il PC.",
      dl_title: "Scarica Digital Detox",
      dl_sub: "Gratuito, open source (MIT), nessun privilegio di amministratore richiesto.",
      dl_rec: "Consigliato",
      dl_win_installer: "Installer Windows",
      dl_win_installer_desc: "Installazione per utente con collegamento Start, avvio automatico opzionale e disinstallazione pulita. Windows 10/11 x64.",
      dl_btn_installer: "Scarica Installer (.exe)",
      dl_win_zip: "Windows Portatile",
      dl_win_zip_desc: "Singolo eseguibile da ~12 MB in archivio zip. Estrai dove vuoi e avvia — nulla da installare.",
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
