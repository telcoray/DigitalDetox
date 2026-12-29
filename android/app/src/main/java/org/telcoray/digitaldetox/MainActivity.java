package org.telcoray.digitaldetox;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.admin.DevicePolicyManager;
import android.content.ComponentName;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.provider.Settings;
import android.text.Editable;
import android.text.InputFilter;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.widget.Button;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONObject;

public final class MainActivity extends Activity {
    private static final int BG = 0xff1a1a2e, PANEL = 0xff242437, EDGE = 0xff34495e;
    private static final int WHITE = 0xffecf0f1, MUTED = 0xffc5d0dc, BLUE = 0xff3498db;
    private static final int RED = 0xffed1d25, GREEN = 0xff90ee90;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final List<LinearLayout> pages = new ArrayList<>();
    private final List<Button> tabs = new ArrayList<>();
    private final List<Button> presets = new ArrayList<>();
    private final List<Button> pomodoroPresets = new ArrayList<>();
    private static final int[] PRESET_MINUTES = {5, 15, 25, 45, 60};
    private static final int[][] POMODORO_PRESETS = {{15, 3, 9}, {25, 5, 15}, {50, 10, 30}};
    private ScrollView scroll;
    private TextView access, unlock, countdown, phase, rounds, peers, pairingCode, syncStatus;
    private Button pause, stop, startPomodoro, sync, changeTimes, fromButton, strictWindowButton;
    private TextView planSummary, dailyHint, strictExitsLeft;
    private TextView blockingText;
    private LinearLayout planEditor, blockingBanner, updateBanner, changelogBanner, localOnlyRow, peersBox;
    private String lastPeersKey = "";
    private android.widget.Switch localOnlySwitch;
    private TextView updateText;
    private Button updateButton;
    private Updater.Info availableUpdate;
    private boolean updating;
    private final EditText[] planFields = new EditText[5];
    private android.widget.Switch daily;
    private LinearLayout scheduleList;
    private Button addTime;
    private EditText minutes;
    private int selected;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout root = column();
        root.setBackgroundColor(BG);
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            var bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            int bottom = Math.max(bars.bottom, insets.getInsets(WindowInsets.Type.ime()).bottom);
            v.setPadding(bars.left + dp(20), bars.top, bars.right + dp(20), bottom);
            return insets;
        });
        setContentView(root);
        LinearLayout header = row();
        header.setPadding(0, dp(8), 0, dp(12));
        ImageView logo = new ImageView(this);
        logo.setImageResource(R.drawable.logo);
        header.addView(logo, dp(32), dp(32));
        TextView brand = label(getString(R.string.app_name), 23, WHITE);
        brand.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        brand.setPadding(dp(10), 0, 0, 0);
        header.addView(brand, new LinearLayout.LayoutParams(0, -2, 1));
        header.addView(button(getString(R.string.settings), PANEL, this::settings));
        root.addView(header);

        LinearLayout nav = row();
        nav.setPadding(dp(4), dp(4), dp(4), dp(4));
        nav.setBackground(shape(PANEL, 17, EDGE));
        String[] names = {getString(R.string.tab_detox), getString(R.string.tab_pomodoro),
            getString(R.string.tab_schedule), getString(R.string.tab_sync)};
        for (int i = 0; i < names.length; i++) {
            int index = i;
            Button tab = button(names[i], PANEL, () -> select(index));
            nav.addView(tab, new LinearLayout.LayoutParams(0, dp(48), 1));
            tabs.add(tab);
        }
        root.addView(nav);

        // Shown on every tab when Accessibility is off (e.g. turned off by Honor/MagicOS)
        blockingBanner = column();
        blockingBanner.setPadding(dp(14), dp(12), dp(14), dp(12));
        blockingBanner.setBackground(shape(0xff381c24, 14, RED));
        blockingText = label(getString(R.string.blocking_off_banner), 14, WHITE);
        blockingBanner.addView(blockingText);
        add(blockingBanner, button(getString(R.string.set_up_blocking), PANEL, this::blockingPermission), 8);
        LinearLayout.LayoutParams bannerParams = new LinearLayout.LayoutParams(-1, -2);
        bannerParams.topMargin = dp(10);
        root.addView(blockingBanner, bannerParams);

        // Shown on every tab when a newer signed APK is available on GitHub Releases
        updateBanner = row();
        updateBanner.setPadding(dp(14), dp(10), dp(10), dp(10));
        updateBanner.setBackground(shape(0xff1e2f44, 14, BLUE));
        updateText = label("", 14, WHITE);
        updateBanner.addView(updateText, new LinearLayout.LayoutParams(0, -2, 1));
        updateButton = button(getString(R.string.update_action), BLUE, this::startUpdate);
        updateBanner.addView(updateButton, new LinearLayout.LayoutParams(-2, dp(40)));
        updateBanner.setVisibility(View.GONE);
        LinearLayout.LayoutParams updateParams = new LinearLayout.LayoutParams(-1, -2);
        updateParams.topMargin = dp(10);
        root.addView(updateBanner, updateParams);

        scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        LinearLayout stack = column();
        scroll.addView(stack);
        root.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
        addChangelogBannerIfPending(stack);
        pages.add(detoxPage());
        pages.add(pomodoroPage());
        pages.add(schedulePage());
        pages.add(syncPage());
        for (LinearLayout page : pages) stack.addView(page);
        select(state == null ? 0 : state.getInt("tab"));
        startForegroundService(new Intent(this, DetoxService.class));
        checkForUpdates();
        askForNotificationsOnce();
    }

    private boolean notificationsMissing() {
        return Build.VERSION.SDK_INT >= 33
            && checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS)
                != android.content.pm.PackageManager.PERMISSION_GRANTED;
    }

    /**
     * Android 13+ shows no notifications until the app asks: without them the break after 45
     * minutes and the warning before a set time go unseen. Asked once, the first time the app is
     * opened (also after an update); Settings → Notifications can ask again.
     */
    private void askForNotificationsOnce() {
        android.content.SharedPreferences prefs = getSharedPreferences("notifications", 0);
        if (!notificationsMissing() || prefs.getBoolean("asked", false)) return;
        prefs.edit().putBoolean("asked", true).apply();
        requestPermissions(new String[]{android.Manifest.permission.POST_NOTIFICATIONS}, 1);
    }

    private void addChangelogBannerIfPending(LinearLayout stack) {
        android.content.SharedPreferences prefs = getSharedPreferences("updater", 0);
        String savedVer = prefs.getString("version", "");
        String savedNotes = prefs.getString("notes", "");
        String current = appVersion();
        if (savedVer.isEmpty() || savedNotes.isEmpty()) return;
        if (!Updater.versionMatches(savedVer, current)) {
            if (!Updater.isNewer(savedVer, current)) {
                prefs.edit().remove("version").remove("notes").apply();
            }
            return;
        }
        changelogBanner = column();
        changelogBanner.setPadding(dp(14), dp(12), dp(12), dp(12));
        changelogBanner.setBackground(shape(0xff1e2f44, 14, BLUE));
        LinearLayout header = row();
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.addView(label(getString(R.string.whats_new_title, savedVer), 15, WHITE),
            new LinearLayout.LayoutParams(0, -2, 1));
        Button check = button("✓", 0xff253951, () -> {
            prefs.edit().remove("version").remove("notes").apply();
            changelogBanner.setVisibility(View.GONE);
        });
        check.setBackground(ripple(0xff253951, 10, BLUE));
        header.addView(check, new LinearLayout.LayoutParams(dp(42), dp(38)));
        changelogBanner.addView(header);
        add(changelogBanner, label(savedNotes, 14, WHITE), 8);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
        lp.topMargin = dp(10);
        stack.addView(changelogBanner, lp);
    }

    private String appVersion() {
        try {
            return getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
        } catch (Exception e) {
            return "0.0.0";
        }
    }

    private void checkForUpdates() {
        String current = appVersion();
        new Thread(() -> {
            Updater.Info info = Updater.checkLatest(current);
            if (info != null) {
                handler.post(() -> {
                    availableUpdate = info;
                    updateText.setText(getString(R.string.update_available, info.version()));
                    updateBanner.setVisibility(View.VISIBLE);
                });
            }
        }).start();
    }

    private void startUpdate() {
        if (availableUpdate == null || updating) return;
        DetoxService s = service();
        if (s != null && s.locked()) return;
        if (!getPackageManager().canRequestPackageInstalls()) {
            toast(getString(R.string.allow_install_hint));
            startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES)
                .setData(android.net.Uri.fromParts("package", getPackageName(), null)));
            return;
        }
        updating = true;
        updateButton.setEnabled(false);
        updateButton.setText(R.string.updating);
        Updater.Info info = availableUpdate;
        if (info.notes() != null && !info.notes().isEmpty()) {
            getSharedPreferences("updater", 0).edit()
                .putString("version", info.version())
                .putString("notes", info.notes())
                .apply();
        }
        String current = appVersion();
        new Thread(() -> {
            try {
                Updater.downloadAndInstall(this, info, current);
            } catch (Exception e) {
                handler.post(() -> {
                    updating = false;
                    updateButton.setEnabled(true);
                    updateButton.setText(R.string.update_action);
                    toast(getString(R.string.update_failed, e.getMessage()));
                });
            }
        }).start();
    }

    @Override protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        if (intent == null || !Updater.ACTION_INSTALL_RESULT.equals(intent.getAction())) return;
        int status = intent.getIntExtra(android.content.pm.PackageInstaller.EXTRA_STATUS, -1);
        if (status == android.content.pm.PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent confirm = Build.VERSION.SDK_INT >= 33
                ? intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent.class)
                : intent.getParcelableExtra(Intent.EXTRA_INTENT);
            if (confirm != null) startActivity(confirm);
        } else {
            updating = false;
            updateButton.setEnabled(true);
            updateButton.setText(R.string.update_action);
            if (status != android.content.pm.PackageInstaller.STATUS_SUCCESS
                    && status != android.content.pm.PackageInstaller.STATUS_FAILURE_ABORTED) {
                String msg = intent.getStringExtra(android.content.pm.PackageInstaller.EXTRA_STATUS_MESSAGE);
                toast(getString(R.string.update_failed, msg != null ? msg : Integer.toString(status)));
            }
        }
    }

    private LinearLayout detoxPage() {
        LinearLayout page = page(getString(R.string.detox_title), getString(R.string.detox_subtitle));
        LinearLayout card = card(page);
        add(card, label(getString(R.string.duration_minutes), 15, MUTED), 0);
        minutes = numberField("25", "1–999", 3);
        minutes.setTextSize(46);
        minutes.setSelectAllOnFocus(true);
        add(card, minutes, 10);
        LinearLayout presetRow = row();
        for (int value : PRESET_MINUTES) {
            Button preset = button(Integer.toString(value), BG, () -> minutes.setText(Integer.toString(value)));
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, dp(48), 1);
            params.setMargins(dp(2), 0, dp(2), 0);
            presetRow.addView(preset, params);
            presets.add(preset);
        }
        add(card, presetRow, 12);
        unlock = label("", 15, MUTED);
        unlock.setGravity(Gravity.CENTER);
        add(card, unlock, 12);
        localOnlyRow = row();
        localOnlyRow.setGravity(Gravity.CENTER_VERTICAL);
        localOnlyRow.addView(label(getString(R.string.only_this_device), 15, MUTED), new LinearLayout.LayoutParams(0, -2, 1));
        localOnlySwitch = new android.widget.Switch(this);
        localOnlyRow.addView(localOnlySwitch);
        localOnlyRow.setVisibility(View.GONE);
        add(card, localOnlyRow, 12);
        minutes.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence text, int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence text, int start, int before, int count) {
                updateUnlock();
                updatePresets();
            }
            @Override public void afterTextChanged(Editable text) {}
        });
        add(page, button(getString(R.string.start_detox), BLUE, this::startDetox), 14);
        access = label("", 14, MUTED);
        add(page, access, 12);
        updateUnlock();
        updatePresets();
        morningCard(page);
        strictWindowCard(page);
        return page;
    }

    // "Wait in the morning", see MorningLock and DetoxService.checkMorning
    private void morningCard(LinearLayout page) {
        LinearLayout card = card(page);
        LinearLayout switchRow = row();
        switchRow.addView(label(getString(R.string.morning_title), 16, WHITE), new LinearLayout.LayoutParams(0, -2, 1));
        android.widget.Switch on = new android.widget.Switch(this);
        on.setChecked(MorningLock.on(this));
        switchRow.addView(on);
        add(card, switchRow, 0);
        LinearLayout choices = row();
        List<Button> buttons = new ArrayList<>();
        Runnable style = () -> {
            boolean enabled = on.isChecked();
            for (int i = 0; i < buttons.size(); i++) {
                boolean active = MorningLock.CHOICES[i] == MorningLock.minutes(this);
                Button b = buttons.get(i);
                b.setEnabled(enabled);
                b.setAlpha(enabled ? 1f : 0.5f);
                b.setBackground(ripple(active ? 0xff253951 : BG, 13, active ? BLUE : EDGE));
            }
        };
        for (int value : MorningLock.CHOICES) {
            Button choice = button(getString(R.string.minutes_short, value), BG, () -> {
                MorningLock.setMinutes(this, value);
                style.run();
            });
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, dp(48), 1);
            params.setMargins(dp(2), 0, dp(2), 0);
            choices.addView(choice, params);
            buttons.add(choice);
        }
        add(card, choices, 12);
        add(card, label(getString(R.string.morning_desc), 14, MUTED), 12);
        on.setOnCheckedChangeListener((v, checked) -> {
            MorningLock.setOn(this, checked);
            style.run();
            if (checked) toast(getString(R.string.from_tomorrow_morning));
        });
        style.run();
    }

    // Optional 2-hour strict window (08:00–18:00) with no emergency exit, plus daily limit counter
    private void strictWindowCard(LinearLayout page) {
        LinearLayout card = card(page);
        add(card, label(getString(R.string.strict_window_title), 16, WHITE), 0);
        LinearLayout pickRow = row();
        pickRow.addView(label(getString(R.string.strict_window_label), 15, MUTED), new LinearLayout.LayoutParams(0, -2, 1));
        strictWindowButton = button("", BG, this::chooseStrictWindow);
        pickRow.addView(strictWindowButton, new LinearLayout.LayoutParams(dp(146), -2));
        add(card, pickRow, 10);
        strictExitsLeft = label("", 14, WHITE);
        add(card, strictExitsLeft, 10);
        add(card, label(getString(R.string.strict_window_desc), 14, MUTED), 8);
        updateStrictCard();
    }

    private void updateStrictCard() {
        if (strictWindowButton == null || strictExitsLeft == null) return;
        int startHour = EmergencyPolicy.strictStartHour(this);
        java.time.LocalDateTime now = java.time.LocalDateTime.now();
        boolean locked = service() != null && service().locked();
        boolean canChange = EmergencyPolicy.canChangeStrictWindow(this, locked, now);
        if (EmergencyPolicy.isStrictHourValid(startHour)) {
            strictWindowButton.setText(EmergencyPolicy.strictWindowText(startHour));
            strictWindowButton.setBackground(ripple(0xff253951, 13, BLUE));
        } else {
            strictWindowButton.setText(R.string.strict_window_off);
            strictWindowButton.setBackground(ripple(BG, 13, BLUE));
        }
        strictWindowButton.setAlpha(canChange ? 1f : 0.6f);
        int remaining = EmergencyPolicy.remainingToday(this, now);
        strictExitsLeft.setText(getString(R.string.emergency_exits_left, remaining, EmergencyPolicy.MAX_DAILY_EXITS));
    }

    /** Says so if it can't be changed now */
    private boolean canChangeStrictWindow() {
        boolean locked = service() != null && service().locked();
        boolean can = EmergencyPolicy.canChangeStrictWindow(this, locked, java.time.LocalDateTime.now());
        if (!can) toast(getString(R.string.strict_window_locked_error));
        return can;
    }

    private void chooseStrictWindow() {
        if (!canChangeStrictWindow()) return;
        int count = EmergencyPolicy.STRICT_MAX_START_HOUR - EmergencyPolicy.STRICT_MIN_START_HOUR + 1;
        // "Off" first, then the hours
        String[] labels = new String[count + 1];
        labels[0] = getString(R.string.strict_window_off);
        int current = EmergencyPolicy.strictStartHour(this);
        int checked = EmergencyPolicy.isStrictHourValid(current) ? current - EmergencyPolicy.STRICT_MIN_START_HOUR + 1 : 0;
        for (int i = 0; i < count; i++) {
            labels[i + 1] = EmergencyPolicy.strictWindowText(EmergencyPolicy.STRICT_MIN_START_HOUR + i);
        }
        new AlertDialog.Builder(this)
            .setTitle(R.string.strict_window_pick_title)
            .setSingleChoiceItems(labels, checked, (d, which) -> {
                // The window may have begun while this was open
                if (canChangeStrictWindow()) {
                    EmergencyPolicy.setStrictStartHour(this,
                        which == 0 ? EmergencyPolicy.UNSET : EmergencyPolicy.STRICT_MIN_START_HOUR + which - 1);
                }
                updateStrictCard();
                d.dismiss();
            })
            .setNegativeButton(R.string.cancel, null)
            .show();
    }

    private LinearLayout pomodoroPage() {
        LinearLayout page = page(getString(R.string.pomodoro_title), getString(R.string.pomodoro_summary, 25, 5, 15));
        LinearLayout card = card(page);
        countdown = label("25:00", 54, WHITE);
        countdown.setTypeface(Typeface.MONOSPACE);
        countdown.setGravity(Gravity.CENTER);
        add(card, countdown, 0);
        phase = label(getString(R.string.until_break, 5), 16, MUTED);
        phase.setGravity(Gravity.CENTER);
        add(card, phase, 4);
        rounds = label(getString(R.string.round_of, 1, 4), 14, 0xffffa3a7);
        rounds.setGravity(Gravity.CENTER);
        add(card, rounds, 16);
        startPomodoro = button(getString(R.string.start_pomodoro), RED, () -> {
            if (!ready()) return;
            confirm(getString(R.string.confirm_start_pomodoro), getString(R.string.start),
                () -> publish(DetoxService.obj("kind", "pomodoro", "start", Session.now(), "plan", PomodoroSettings.plan(this))));
        });
        add(page, startPomodoro, 14);
        planSummary = (TextView) page.getChildAt(1);
        LinearLayout actions = row();
        pause = button(getString(R.string.pause), PANEL, this::togglePause);
        stop = button(getString(R.string.stop), PANEL, () -> {
            DetoxService s = service();
            if (s != null && !s.locked() && "pomodoro".equals(s.shared.optString("kind"))) {
                s.update(DetoxService.obj("kind", "idle"));
            }
        });
        actions.addView(pause, new LinearLayout.LayoutParams(0, -2, 1));
        LinearLayout.LayoutParams right = new LinearLayout.LayoutParams(0, -2, 1);
        right.leftMargin = dp(8);
        actions.addView(stop, right);
        add(page, actions, 12);
        changeTimes = button(getString(R.string.change_times), PANEL, this::editPlan);
        add(page, changeTimes, 8);
        planEditor = planEditor(page);

        // "Start on its own each day", see PomodoroSettings and DetoxService.checkDaily
        LinearLayout card2 = card(page);
        LinearLayout switchRow = row();
        switchRow.addView(label(getString(R.string.daily_pomodoro_title), 16, WHITE), new LinearLayout.LayoutParams(0, -2, 1));
        daily = new android.widget.Switch(this);
        daily.setChecked(PomodoroSettings.auto(this));
        daily.setOnCheckedChangeListener((v, on) -> {
            PomodoroSettings.setAuto(this, on);
            updateDaily();
        });
        switchRow.addView(daily);
        add(card2, switchRow, 0);
        LinearLayout fromRow = row();
        fromRow.addView(label(getString(R.string.daily_from), 16, WHITE), new LinearLayout.LayoutParams(0, -2, 1));
        fromButton = button("", BG, this::chooseFrom);
        fromRow.addView(fromButton, new LinearLayout.LayoutParams(dp(110), -2));
        add(card2, fromRow, 10);
        int[] days = {PomodoroSettings.days(this)};
        add(card2, dayChips(days, () -> {
            PomodoroSettings.setDays(this, days[0]);
            updateDaily();
        }), 10);
        dailyHint = label("", 14, MUTED);
        add(card2, dailyHint, 10);
        updateDaily();
        return page;
    }

    private void updateDaily() {
        int from = PomodoroSettings.from(this);
        fromButton.setText(PomodoroSettings.timeText(from));
        fromButton.setEnabled(daily.isChecked());
        fromButton.setAlpha(daily.isChecked() ? 1f : 0.5f);
        dailyHint.setText(getString(R.string.daily_hint, Schedule.daysText(this, PomodoroSettings.days(this)),
            PomodoroSettings.timeText(from)));
    }

    private void chooseFrom() {
        int[] clock = {PomodoroSettings.from(this)};
        LinearLayout box = column();
        box.setPadding(dp(22), dp(8), dp(22), 0);
        add(box, timeWheel(clock), 0);
        new AlertDialog.Builder(this).setTitle(R.string.daily_start_from_title).setView(box)
            .setPositiveButton(R.string.save, (d, w) -> {
                PomodoroSettings.setFrom(this, clock[0]);
                updateDaily();
            })
            .setNegativeButton(R.string.cancel, null).show();
    }

    /** Two vertical wheels, hours and minutes, that change `clock` (minutes after midnight) in place */
    private LinearLayout timeWheel(int[] clock) {
        LinearLayout wheel = row();
        wheel.setGravity(Gravity.CENTER);
        wheel.setPadding(0, dp(4), 0, dp(4));
        wheel.setBackground(shape(BG, 14, EDGE));
        android.widget.NumberPicker hours = wheelOf(23, clock[0] / 60);
        android.widget.NumberPicker minutes = wheelOf(59, clock[0] % 60);
        hours.setOnValueChangedListener((p, old, now) -> clock[0] = now * 60 + clock[0] % 60);
        minutes.setOnValueChangedListener((p, old, now) -> clock[0] = clock[0] / 60 * 60 + now);
        wheel.addView(hours, new LinearLayout.LayoutParams(dp(84), dp(170)));
        TextView colon = label(":", 30, WHITE);
        colon.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        colon.setPadding(dp(8), 0, dp(8), dp(4));
        wheel.addView(colon);
        wheel.addView(minutes, new LinearLayout.LayoutParams(dp(84), dp(170)));
        return wheel;
    }

    private android.widget.NumberPicker wheelOf(int max, int value) {
        android.widget.NumberPicker picker = new android.widget.NumberPicker(this);
        String[] names = new String[max + 1];
        for (int i = 0; i <= max; i++) names[i] = String.format(java.util.Locale.ROOT, "%02d", i);
        picker.setMinValue(0);
        picker.setMaxValue(max);
        picker.setDisplayedValues(names);
        picker.setValue(value);
        picker.setWrapSelectorWheel(true);
        // Scroll only: no keyboard popping up when the middle number is tapped
        picker.setDescendantFocusability(android.view.ViewGroup.FOCUS_BLOCK_DESCENDANTS);
        picker.setTextColor(WHITE);
        picker.setTextSize(dp(28));
        picker.setSelectionDividerHeight(dp(1));
        return picker;
    }

    /** A row of day buttons, Monday first; `days` holds the bits (see Schedule) and is changed in place */
    private LinearLayout dayChips(int[] days, Runnable changed) {
        LinearLayout chips = row();
        String[] dayNames = getResources().getStringArray(R.array.day_short);
        for (int i = 0; i < 7; i++) {
            int bit = 1 << i;
            Button chip = button(dayNames[i], BG, () -> {});
            chip.setTextSize(13);
            chip.setPadding(0, dp(6), 0, dp(6));
            Runnable style = () -> {
                boolean on = (days[0] & bit) != 0;
                chip.setBackground(ripple(on ? 0xff253951 : BG, 11, on ? BLUE : EDGE));
                chip.setTextColor(on ? WHITE : MUTED);
            };
            style.run();
            chip.setOnClickListener(v -> {
                days[0] ^= bit;
                style.run();
                changed.run();
            });
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, dp(42), 1);
            params.setMargins(dp(2), 0, dp(2), 0);
            chips.addView(chip, params);
        }
        return chips;
    }

    // The Schedule tab: detoxes at set times (see Schedule and DetoxService.checkSchedule)
    private LinearLayout schedulePage() {
        LinearLayout page = page(getString(R.string.schedule_title), getString(R.string.schedule_subtitle));
        scheduleList = column();
        add(page, scheduleList, 0);
        addTime = button(getString(R.string.add_a_time), BLUE, () -> editTime(-1));
        add(page, addTime, 18);
        add(page, label(getString(R.string.schedule_hint), 14, MUTED), 14);
        updateSchedule();

        // "Break after 45 minutes", like Windows' Schedule tab (see BreakReminder)
        LinearLayout breakCard = card(page);
        LinearLayout breakRow = row();
        breakRow.addView(label(getString(R.string.break_reminder_title), 16, WHITE), new LinearLayout.LayoutParams(0, -2, 1));
        android.widget.Switch breakSwitch = new android.widget.Switch(this);
        breakSwitch.setChecked(BreakReminder.on(this));
        breakSwitch.setOnCheckedChangeListener((v, checked) -> {
            BreakReminder.setOn(this, checked);
            DetoxService s = service();
            if (s != null) s.resetBreakReminder();
        });
        breakRow.addView(breakSwitch);
        add(breakCard, breakRow, 0);
        add(breakCard, label(getString(R.string.break_reminder_desc), 14, MUTED), 10);
        return page;
    }

    private void updateSchedule() {
        scheduleList.removeAllViews();
        List<Schedule.Time> times = Schedule.load(this);
        if (times.isEmpty()) add(scheduleList, label(getString(R.string.no_set_times), 16, MUTED), 18);
        for (int i = 0; i < times.size(); i++) {
            Schedule.Time time = times.get(i);
            int index = i;
            LinearLayout card = card(scheduleList);
            LinearLayout line = row();
            LinearLayout text = column();
            text.addView(label(PomodoroSettings.timeText(time.hour() * 60 + time.minute()), 26, WHITE));
            text.addView(label(getString(R.string.schedule_item_meta, Schedule.daysText(this, time.days()), time.minutes()), 14, MUTED));
            line.addView(text, new LinearLayout.LayoutParams(0, -2, 1));
            line.addView(button(getString(R.string.edit), PANEL, () -> editTime(index)), new LinearLayout.LayoutParams(dp(76), -2));
            LinearLayout.LayoutParams right = new LinearLayout.LayoutParams(dp(88), -2);
            right.leftMargin = dp(6);
            line.addView(button(getString(R.string.remove), PANEL, () -> {
                List<Schedule.Time> list = Schedule.load(this);
                if (index < list.size()) list.remove(index);
                Schedule.save(this, list);
                updateSchedule();
            }), right);
            card.addView(line);
        }
        addTime.setVisibility(times.size() < Schedule.MAX ? View.VISIBLE : View.GONE);
    }

    /** Adds a set time (`index` -1) or changes one */
    private void editTime(int index) {
        List<Schedule.Time> times = Schedule.load(this);
        Schedule.Time old = index >= 0 && index < times.size() ? times.get(index) : new Schedule.Time(13, 0, 30, Schedule.EVERY_DAY);
        int[] clock = {old.hour() * 60 + old.minute()};
        int[] days = {old.days()};
        LinearLayout box = column();
        box.setPadding(dp(22), dp(8), dp(22), 0);
        add(box, label(getString(R.string.field_time), 14, MUTED), 0);
        add(box, timeWheel(clock), 4);
        add(box, label(getString(R.string.field_minutes), 14, MUTED), 12);
        EditText length = numberField(Integer.toString(old.minutes()), "1–999", 3);
        add(box, length, 4);
        add(box, label(getString(R.string.field_days), 14, MUTED), 12);
        TextView daysError = label("", 13, RED);
        add(box, dayChips(days, () -> daysError.setText("")), 4);
        add(box, daysError, 4);
        AlertDialog dialog = new AlertDialog.Builder(this).setTitle(index >= 0 ? R.string.change_the_time : R.string.add_a_time)
            .setView(box).setPositiveButton(R.string.save, null).setNegativeButton(R.string.cancel, null).create();
        dialog.setOnShowListener(d -> dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
            int minutes;
            try { minutes = Integer.parseInt(length.getText().toString().trim()); }
            catch (NumberFormatException e) { minutes = 0; }
            if (minutes < 1 || minutes > 999) {
                length.setError(getString(R.string.number_range_error, 1, 999));
                return;
            }
            if (days[0] == 0) {
                daysError.setText(R.string.pick_one_day_error);
                return;
            }
            Schedule.Time time = new Schedule.Time(clock[0] / 60, clock[0] % 60, minutes, days[0]);
            List<Schedule.Time> list = Schedule.load(this);
            if (index >= 0 && index < list.size()) list.set(index, time);
            else if (list.size() < Schedule.MAX) list.add(time);
            Schedule.save(this, list);
            updateSchedule();
            dialog.dismiss();
        }));
        dialog.show();
    }

    /**
     * "Change times", right on the page: the same choices as in the Windows app, with the same
     * limits. Hidden until the button is pressed, and while a Pomodoro runs.
     */
    private LinearLayout planEditor(LinearLayout page) {
        String[] names = {getString(R.string.plan_focus), getString(R.string.plan_short_break),
            getString(R.string.plan_long_break), getString(R.string.plan_rounds), getString(R.string.plan_total)};
        String[] keys = {"work", "short_break", "long_break", "rounds", "total"};
        int[] min = {1, 1, 1, 1, 0}, max = {180, 120, 120, 8, 50};
        LinearLayout editor = card(page);
        ((LinearLayout.LayoutParams) editor.getLayoutParams()).topMargin = dp(8);
        LinearLayout presetRow = row();
        for (int[] preset : POMODORO_PRESETS) {
            Button chip = button(preset[0] + " / " + preset[1], BG, () -> {
                int[] values = {preset[0], preset[1], preset[2], 4, 0};
                for (int i = 0; i < 5; i++) {
                    planFields[i].setError(null);
                    planFields[i].setText(i == 4 ? "" : Integer.toString(values[i]));
                }
                updatePlanPresetHighlights();
            });
            LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(0, dp(42), 1);
            params.setMargins(dp(3), 0, dp(3), 0);
            presetRow.addView(chip, params);
            pomodoroPresets.add(chip);
        }
        add(editor, presetRow, 0);
        TextWatcher presetWatcher = new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) { updatePlanPresetHighlights(); }
            @Override public void afterTextChanged(Editable s) {}
        };
        for (int i = 0; i < 5; i++) {
            LinearLayout line = row();
            line.addView(label(names[i], 15, WHITE), new LinearLayout.LayoutParams(0, -2, 1));
            planFields[i] = numberField("", i == 4 ? getString(R.string.no_limit) : "", 3);
            planFields[i].addTextChangedListener(presetWatcher);
            line.addView(planFields[i], new LinearLayout.LayoutParams(dp(104), -2));
            add(editor, line, i == 0 ? 12 : 10);
        }
        LinearLayout buttons = row();
        buttons.addView(button(getString(R.string.cancel), BG, this::closePlan), new LinearLayout.LayoutParams(0, -2, 1));
        LinearLayout.LayoutParams right = new LinearLayout.LayoutParams(0, -2, 1);
        right.leftMargin = dp(8);
        buttons.addView(button(getString(R.string.save), BLUE, () -> {
            JSONObject saved = new JSONObject();
            for (int i = 0; i < 5; i++) {
                String text = planFields[i].getText().toString().trim();
                int value;
                try { value = text.isEmpty() && i == 4 ? 0 : Integer.parseInt(text); }
                catch (NumberFormatException e) { value = -1; }
                if (value < min[i] || value > max[i]) {
                    planFields[i].setError(getString(R.string.number_range_error, min[i], max[i]));
                    planFields[i].requestFocus();
                    return;
                }
                try { saved.put(keys[i], value); }
                catch (org.json.JSONException e) { throw new IllegalStateException(e); }
            }
            PomodoroSettings.savePlan(this, saved);
            closePlan();
        }), right);
        add(editor, buttons, 16);
        editor.setVisibility(View.GONE);
        return editor;
    }

    private void editPlan() {
        Session.Plan plan = savedPlan();
        long[] values = {plan.work() / 60000, plan.shortBreak() / 60000, plan.longBreak() / 60000, plan.rounds(), plan.total()};
        for (int i = 0; i < 5; i++) {
            planFields[i].setError(null);
            planFields[i].setText(i == 4 && values[i] == 0 ? "" : Long.toString(values[i]));
        }
        updatePlanPresetHighlights();
        planEditor.setVisibility(View.VISIBLE);
        changeTimes.setVisibility(View.GONE);
    }

    private void closePlan() {
        View focused = getCurrentFocus();
        if (focused != null) {
            getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(focused.getWindowToken(), 0);
            focused.clearFocus();
        }
        planEditor.setVisibility(View.GONE);
        changeTimes.setVisibility(View.VISIBLE);
    }

    /** The lengths a Pomodoro started here would have */
    private Session.Plan savedPlan() {
        return Session.Plan.of(DetoxService.obj("plan", PomodoroSettings.plan(this)));
    }

    private LinearLayout syncPage() {
        LinearLayout page = page(getString(R.string.sync_title), getString(R.string.sync_subtitle));
        LinearLayout card = card(page);
        add(card, label(getString(R.string.paired_devices), 16, WHITE), 0);
        peers = label(getString(R.string.no_paired_online), 16, MUTED);
        add(card, peers, 10);
        peersBox = column();
        add(card, peersBox, 6);
        sync = button(getString(R.string.enable_sync), PANEL, this::toggleSync);
        add(card, sync, 14);
        pairingCode = label("", 34, BLUE);
        pairingCode.setTypeface(Typeface.MONOSPACE);
        pairingCode.setGravity(Gravity.CENTER);
        add(card, pairingCode, 12);
        syncStatus = label("", 14, MUTED);
        add(card, syncStatus, 8);
        add(page, button(getString(R.string.pair_a_device), BLUE, this::chooseRoleAndPair), 14);
        add(page, button(getString(R.string.enter_a_code), PANEL, this::enterCode), 8);
        return page;
    }

    private void chooseRoleAndPair() {
        if (!ready()) return;
        String[] labels = {
            getString(R.string.role_own),
            getString(R.string.role_partner),
            getString(R.string.role_child),
            getString(R.string.role_friend),
        };
        String[] keys = {"own", "partner", "child", "friend"};
        new AlertDialog.Builder(this)
            .setTitle(R.string.choose_role_title)
            .setItems(labels, (d, which) -> {
                if (ready()) service().invite(keys[which]);
            })
            .setNegativeButton(R.string.cancel, null)
            .show();
    }

    private void choosePeerDuration(String peerId, String peerName, boolean enforce) {
        int[] choices = enforce ? new int[]{5, 15, 30, 60} : new int[]{5, 10, 15, 30};
        String[] items = new String[choices.length];
        for (int i = 0; i < choices.length; i++) items[i] = getString(R.string.minutes_short, choices[i]);
        new AlertDialog.Builder(this)
            .setTitle(getString(enforce ? R.string.enforce_detox_title : R.string.suggest_break_title, peerName))
            .setItems(items, (d, which) -> {
                DetoxService s = service();
                if (s != null) {
                    int mins = choices[which];
                    s.sendRequest(peerId, mins, enforce);
                    toast(getString(enforce ? R.string.detox_sent : R.string.suggestion_sent, mins));
                }
            })
            .setNegativeButton(R.string.cancel, null)
            .show();
    }

    private void renamePeer(String peerId, String ownName) {
        DetoxService s = service();
        if (s == null) return;
        EditText name = new EditText(this);
        name.setSingleLine();
        name.setInputType(android.text.InputType.TYPE_CLASS_TEXT | android.text.InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        name.setFilters(new android.text.InputFilter[]{new android.text.InputFilter.LengthFilter(Links.MAX_NICKNAME)});
        name.setText(s.nameOf(peerId, ownName));
        name.setHint(ownName);
        name.selectAll();
        LinearLayout box = column();
        box.setPadding(dp(22), dp(8), dp(22), 0);
        box.addView(name);
        new AlertDialog.Builder(this)
            .setTitle(R.string.rename_title)
            .setMessage(getString(R.string.rename_message, ownName))
            .setView(box)
            .setPositiveButton(R.string.save, (d, which) -> {
                DetoxService now = service();
                if (now != null) now.rename(peerId, name.getText().toString());
            })
            .setNegativeButton(R.string.cancel, null)
            .show();
    }

    private void enterCode() {
        if (!ready()) return;
        EditText code = numberField("", getString(R.string.six_digit_code_hint), 6);
        LinearLayout box = column();
        box.setPadding(dp(22), dp(8), dp(22), 0);
        box.addView(code);
        AlertDialog dialog = new AlertDialog.Builder(this).setTitle(R.string.enter_a_code)
            .setMessage(R.string.enter_code_message)
            .setView(box).setPositiveButton(R.string.pair, null).setNegativeButton(R.string.cancel, null).create();
        dialog.setOnShowListener(d -> dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
            String value = code.getText().toString();
            if (!value.matches("[0-9]{6}")) {
                code.setError(getString(R.string.enter_six_digits_error));
            } else if (ready()) {
                service().join(value);
                dialog.dismiss();
            }
        }));
        dialog.show();
    }

    private void startDetox() {
        if (!ready()) return;
        int value = duration();
        if (value < 1) {
            minutes.setError(getString(R.string.enter_minutes_error));
            return;
        }
        DetoxService s = service();
        boolean localOnly = s != null && s.hasOnlinePeers() && localOnlySwitch != null && localOnlySwitch.isChecked();
        int prompt = localOnly ? R.string.confirm_block_phone_only : R.string.confirm_block_phone;
        confirm(getString(prompt, value), getString(R.string.start), () -> {
            JSONObject detox = DetoxService.obj("kind", "detox", "ends_at", Session.now() + value * 60000L);
            if (localOnly) {
                if (ready()) service().publishLocal(detox);
            } else {
                publish(detox);
            }
        });
    }

    private int duration() {
        try { return Integer.parseInt(minutes.getText().toString()); }
        catch (NumberFormatException e) { return 0; }
    }

    private void updateUnlock() {
        int value = duration();
        if (value < 1) {
            unlock.setText(R.string.choose_duration_hint);
            return;
        }
        String time = android.text.format.DateFormat.getTimeFormat(this)
            .format(new java.util.Date(Session.now() + value * 60000L));
        unlock.setText(getString(R.string.unlocks_at, time));
    }

    private void updatePresets() {
        int value = duration();
        for (int i = 0; i < presets.size(); i++) {
            boolean active = PRESET_MINUTES[i] == value;
            Button preset = presets.get(i);
            preset.setSelected(active);
            preset.setBackground(ripple(active ? 0xff253951 : BG, 13, active ? BLUE : EDGE));
        }
    }

    private void updatePlanPresetHighlights() {
        if (planFields[4] == null) return;
        String work = planFields[0].getText().toString().trim();
        String shortBreak = planFields[1].getText().toString().trim();
        String longBreak = planFields[2].getText().toString().trim();
        String rounds = planFields[3].getText().toString().trim();
        String total = planFields[4].getText().toString().trim();
        for (int i = 0; i < pomodoroPresets.size(); i++) {
            int[] p = POMODORO_PRESETS[i];
            boolean active = work.equals(Integer.toString(p[0]))
                && shortBreak.equals(Integer.toString(p[1]))
                && longBreak.equals(Integer.toString(p[2]))
                && rounds.equals("4")
                && (total.isEmpty() || total.equals("0"));
            Button chip = pomodoroPresets.get(i);
            chip.setSelected(active);
            chip.setBackground(ripple(active ? 0xff471c25 : BG, 13, active ? RED : EDGE));
        }
    }

    private void togglePause() {
        DetoxService s = service();
        if (s == null || s.locked() || !"pomodoro".equals(s.shared.optString("kind"))) return;
        long start = s.shared.optLong("start");
        long now = Session.now();
        JSONObject updated = s.shared.has("paused_at")
            ? DetoxService.obj("kind", "pomodoro", "start", start + Math.max(0, now - s.shared.optLong("paused_at")))
            : DetoxService.obj("kind", "pomodoro", "start", start, "paused_at", now);
        // The lengths chosen where it was started go along, or the other devices would lose them
        JSONObject plan = s.shared.optJSONObject("plan");
        if (plan != null) {
            try {
                updated.put("plan", plan);
            } catch (org.json.JSONException e) {
                throw new IllegalStateException(e);
            }
        }
        s.update(updated);
    }

    private void toggleSync() {
        DetoxService s = service();
        if (s == null || s.locked()) return;
        if (s.syncEnabled) {
            s.setSync(false);
        } else if (ready()) {
            confirm(getString(R.string.confirm_enable_sync), getString(R.string.enable),
                () -> { if (ready()) service().setSync(true); });
        }
    }

    private void settings() {
        String[] options = {getString(R.string.setting_blocking), getString(R.string.setting_notifications),
            getString(R.string.setting_battery), getString(R.string.setting_admin),
            getString(R.string.setting_forget), getString(R.string.setting_stop_service)};
        new AlertDialog.Builder(this).setTitle(R.string.settings).setItems(options, (d, which) -> {
            switch (which) {
                case 0 -> blockingPermission();
                case 1 -> {
                    if (notificationsMissing()) {
                        requestPermissions(new String[]{android.Manifest.permission.POST_NOTIFICATIONS}, 1);
                    } else {
                        startActivity(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                            .putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName()));
                    }
                }
                case 2 -> new AlertDialog.Builder(this).setTitle(R.string.battery_title)
                    .setMessage(R.string.battery_message)
                    .setPositiveButton(R.string.battery_button, (a, b) ->
                        startActivity(new Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)))
                    .setNegativeButton(R.string.close, null).show();
                case 3 -> confirm(getString(R.string.admin_message), getString(R.string.continue_action),
                    () -> startActivity(new Intent(DevicePolicyManager.ACTION_ADD_DEVICE_ADMIN)
                        .putExtra(DevicePolicyManager.EXTRA_DEVICE_ADMIN, new ComponentName(this, DetoxAdmin.class))));
                case 4 -> confirm(getString(R.string.forget_confirm), getString(R.string.forget), () -> {
                    if (service() != null) service().unpair();
                });
                case 5 -> stopBackgroundService();
            }
        }).setNegativeButton(R.string.close, null).show();
    }

    // The guide to turning blocking on. From Android 13, an app installed from a file (not from
    // a store) can't have its accessibility switch turned on until "Allow restricted settings"
    // is chosen in its App info, and that menu item only appears after the grey switch has been
    // tapped once. So the guide goes step by step: each time the user comes back without
    // blocking on, it offers the next step (see onResume).
    private enum Step { NONE, ACCESSIBILITY, APP_INFO }
    private Step step = Step.NONE;
    private final Runnable guide = this::continueGuide;

    /** On in Android's settings, but Android hasn't started it: only turning it off and on helps */
    private boolean blockingStalled() { return BlockService.instance == null && BlockService.switchedOn(this); }

    private void blockingPermission() {
        if (blockingStalled()) {
            new AlertDialog.Builder(this).setTitle(R.string.blocking_stalled_title)
                .setMessage(R.string.blocking_stalled_message)
                .setPositiveButton(R.string.open_accessibility, (d, w) -> openAccessibility())
                .setNegativeButton(R.string.close, null).show();
            return;
        }
        confirm(getString(installedFromFile() ? R.string.blocking_message_file : R.string.blocking_message_store),
            getString(R.string.open_accessibility), this::openAccessibility);
    }

    private void openAccessibility() {
        step = Step.ACCESSIBILITY;
        startActivity(new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS));
    }

    private void openAppInfo() {
        step = Step.APP_INFO;
        startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
            .setData(android.net.Uri.fromParts("package", getPackageName(), null)));
    }

    /** Back from a step of the guide: offers the next one, unless blocking is on now */
    private void continueGuide() {
        Step from = step;
        step = Step.NONE;
        if (from == Step.NONE || BlockService.instance != null) return;
        if (blockingStalled()) {
            blockingPermission();
        } else if (from == Step.ACCESSIBILITY && installedFromFile()) {
            new AlertDialog.Builder(this).setTitle(R.string.restricted_title)
                .setMessage(R.string.restricted_message)
                .setPositiveButton(R.string.open_app_info, (d, w) -> openAppInfo())
                .setNeutralButton(R.string.try_again, (d, w) -> openAccessibility())
                .setNegativeButton(R.string.close, null).show();
        } else {
            new AlertDialog.Builder(this).setTitle(R.string.turn_blocking_on_title)
                .setMessage(R.string.turn_blocking_on_message)
                .setPositiveButton(R.string.open_accessibility, (d, w) -> openAccessibility())
                .setNegativeButton(R.string.close, null).show();
        }
    }

    /** Installed from an APK file rather than a store: Android 13+ then restricts accessibility */
    private boolean installedFromFile() {
        if (Build.VERSION.SDK_INT < 33) return false;
        try {
            int source = getPackageManager().getInstallSourceInfo(getPackageName()).getPackageSource();
            return source != android.content.pm.PackageInstaller.PACKAGE_SOURCE_STORE;
        } catch (android.content.pm.PackageManager.NameNotFoundException e) {
            return true;
        }
    }

    private void stopBackgroundService() {
        DetoxService s = service();
        if (s == null || s.locked() || "pomodoro".equals(s.shared.optString("kind"))) {
            toast(getString(R.string.finish_session_first));
            return;
        }
        s.setSync(false);
        stopService(new Intent(this, DetoxService.class));
        finish();
    }

    private DetoxService service() { return DetoxService.instance; }

    private void publish(JSONObject session) {
        if (ready()) service().publish(session);
    }

    private boolean ready() {
        if (service() == null) toast(getString(R.string.service_starting));
        else if (BlockService.instance == null) toast(getString(blockingStalled() ? R.string.blocking_stalled_banner : R.string.enable_blocking_first));
        else if (service().locked()) toast(getString(R.string.session_already_running));
        else return true;
        return false;
    }

    private void confirm(String message, String action, Runnable run) {
        new AlertDialog.Builder(this).setTitle(R.string.app_name).setMessage(message)
            .setPositiveButton(action, (d, w) -> run.run()).setNegativeButton(R.string.cancel, null).show();
    }

    private void toast(String message) { Toast.makeText(this, message, Toast.LENGTH_LONG).show(); }

    private void select(int index) {
        selected = index;
        for (int i = 0; i < pages.size(); i++) {
            boolean active = i == index;
            pages.get(i).setVisibility(active ? View.VISIBLE : View.GONE);
            Button tab = tabs.get(i);
            tab.setSelected(active);
            tab.setTextColor(active ? WHITE : MUTED);
            tab.setBackground(ripple(active ? 0xff253951 : PANEL, 13, active ? BLUE : PANEL));
        }
        scroll.scrollTo(0, 0);
    }

    private final Runnable refresh = new Runnable() {
        @Override public void run() {
            boolean enabled = BlockService.instance != null;
            blockingBanner.setVisibility(enabled ? View.GONE : View.VISIBLE);
            if (!enabled) blockingText.setText(blockingStalled() ? R.string.blocking_stalled_banner : R.string.blocking_off_banner);
            access.setText(R.string.blocking_enabled);
            access.setTextColor(GREEN);
            access.setVisibility(enabled ? View.VISIBLE : View.GONE);
            updateUnlock();
            updateStrictCard();
            DetoxService s = service();
            if (s != null) {
                refreshSession(s);
            } else if (localOnlyRow != null) {
                localOnlyRow.setVisibility(View.GONE);
                if (localOnlySwitch != null) localOnlySwitch.setChecked(false);
            }
            handler.postDelayed(this, 1000);
        }
    };

    private void refreshSession(DetoxService s) {
        boolean onlinePeers = s.hasOnlinePeers();
        if (localOnlyRow != null) {
            localOnlyRow.setVisibility(onlinePeers ? View.VISIBLE : View.GONE);
            if (!onlinePeers && localOnlySwitch != null) localOnlySwitch.setChecked(false);
        }
        boolean running = "pomodoro".equals(s.shared.optString("kind"));
        boolean paused = running && s.shared.has("paused_at");
        Session.Phase current = Session.phase(s.shared, Session.now());
        Session.Plan plan = running ? Session.Plan.of(s.shared) : savedPlan();
        long workMin = plan.work() / 60000, shortMin = plan.shortBreak() / 60000, longMin = plan.longBreak() / 60000;
        planSummary.setText(plan.total() > 0
            ? getString(R.string.pomodoro_summary_total, workMin, shortMin, longMin, plan.total())
            : getString(R.string.pomodoro_summary, workMin, shortMin, longMin));
        if (running && planEditor.getVisibility() == View.VISIBLE) closePlan();
        changeTimes.setVisibility(running || planEditor.getVisibility() == View.VISIBLE ? View.GONE : View.VISIBLE);
        int round = running ? current.round() : 1;
        countdown.setText(running ? Session.time(current.remaining()) : Session.time(plan.work()));
        phase.setText(paused ? getString(R.string.paused)
            : current.locked() && running ? getString(R.string.break_in_progress)
            : getString(R.string.until_break, plan.breakAfter(round) / 60000));
        rounds.setText(getString(R.string.round_of, round, plan.rounds()));
        startPomodoro.setVisibility(running ? View.GONE : View.VISIBLE);
        ((View) pause.getParent()).setVisibility(running ? View.VISIBLE : View.GONE);
        pause.setText(paused ? R.string.resume : R.string.pause);
        pause.setEnabled(!s.locked());
        stop.setEnabled(!s.locked());
        sync.setText(s.syncEnabled ? R.string.sync_enabled_turn_off : R.string.enable_sync);
        pairingCode.setText(s.code);
        pairingCode.setVisibility(s.code.isEmpty() ? View.GONE : View.VISIBLE);
        syncStatus.setText(s.status);
        syncStatus.setVisibility(s.status.isEmpty() ? View.GONE : View.VISIBLE);
        long now = SystemClock.elapsedRealtime();
        StringBuilder key = new StringBuilder();
        key.append(s.syncEnabled);
        for (var entry : s.sortedPeers()) {
            String pid = entry.getKey();
            Long seen = s.seen.get(pid);
            boolean online = seen != null && now - seen < 10000;
            String role = s.roleOf(pid);
            String st = online && !"friend".equals(role) && !"other".equals(role) ? peerStatusText(s.peerShared.get(pid)) : "";
            key.append('|').append(pid).append(':').append(s.nameOf(pid, entry.getValue())).append(':').append(online)
                .append(':').append(s.forms.get(pid)).append(':').append(role).append(':').append(st);
        }
        String nextKey = key.toString();
        if (!nextKey.equals(lastPeersKey)) {
            lastPeersKey = nextKey;
            peers.setVisibility(s.peers.isEmpty() ? View.VISIBLE : View.GONE);
            peers.setText(R.string.no_devices_discovered);
            peersBox.removeAllViews();
            for (var entry : s.sortedPeers()) {
                String pid = entry.getKey();
                String pname = s.nameOf(pid, entry.getValue());
                Long seen = s.seen.get(pid);
                boolean online = seen != null && now - seen < 10000;
                String role = s.roleOf(pid);
                String form = s.forms.get(pid);
                String st = online && !"friend".equals(role) && !"other".equals(role) ? peerStatusText(s.peerShared.get(pid)) : "";
                LinearLayout item = row();
                item.setGravity(Gravity.CENTER_VERTICAL);
                item.setPadding(0, dp(6), 0, dp(6));

                // Dot and icon in columns of their own, so names and statuses line up under each other
                TextView dot = label("●", 16, online ? GREEN : MUTED);
                item.addView(dot, new LinearLayout.LayoutParams(dp(20), -2));
                int icon = "desktop".equals(form) ? R.drawable.device_desktop : "laptop".equals(form) ? R.drawable.device_laptop
                    : "tablet".equals(form) ? R.drawable.device_tablet : "phone".equals(form) ? R.drawable.device_phone : 0;
                android.widget.ImageView iconView = new android.widget.ImageView(this);
                if (icon != 0) iconView.setImageResource(icon);
                LinearLayout.LayoutParams iconParams = new LinearLayout.LayoutParams(dp(20), dp(20));
                iconParams.rightMargin = dp(10);
                item.addView(iconView, iconParams);

                String roleBadge = roleBadgeText(role);
                LinearLayout infoCol = column();
                TextView titleView = label(roleBadge.isEmpty() ? pname : pname + " · " + roleBadge, 16, WHITE);
                infoCol.addView(titleView);
                // Tap the name to change it
                infoCol.setOnClickListener(v -> renamePeer(pid, entry.getValue()));
                String sub = !online ? getString(R.string.status_offline)
                    : !st.isEmpty() ? getString(R.string.status_online_with, st)
                    : getString(R.string.status_online);
                infoCol.addView(label(sub, 13, MUTED));
                item.addView(infoCol, new LinearLayout.LayoutParams(0, -2, 1));

                boolean canSuggest = s.syncEnabled && online && ("partner".equals(role) || "friend".equals(role));
                boolean canEnforce = s.syncEnabled && online && "child".equals(role);
                if (canSuggest || canEnforce) {
                    Button act = button(getString(canEnforce ? R.string.action_detox : R.string.action_suggest),
                        0xff253951, () -> choosePeerDuration(pid, pname, canEnforce));
                    act.setBackground(ripple(0xff253951, 10, BLUE));
                    item.addView(act, new LinearLayout.LayoutParams(-2, dp(38)));
                }
                peersBox.addView(item);
            }
        }
    }

    private String roleBadgeText(String role) {
        return switch (role) {
            case "partner" -> getString(R.string.role_partner_short);
            case "child" -> getString(R.string.role_child_short);
            case "parent" -> getString(R.string.role_parent_short);
            case "friend" -> getString(R.string.role_friend_short);
            default -> "";
        };
    }

    private String peerStatusText(JSONObject sh) {
        if (sh == null) return "";
        String kind = sh.optString("kind", "");
        if ("detox".equals(kind) && sh.optLong("ends_at", 0) > Session.now()) return getString(R.string.peer_in_detox);
        if ("pomodoro".equals(kind)) return getString(sh.has("paused_at") ? R.string.peer_paused : R.string.peer_in_pomodoro);
        return "";
    }

    @Override protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        state.putInt("tab", selected);
        state.putString("duration", minutes.getText().toString());
        // Android may close the app while its settings are open
        state.putString("guide", step.name());
    }

    @Override protected void onRestoreInstanceState(Bundle state) {
        super.onRestoreInstanceState(state);
        minutes.setText(state.getString("duration", "25"));
        step = Step.valueOf(state.getString("guide", Step.NONE.name()));
    }

    @Override protected void onResume() {
        super.onResume();
        handler.post(refresh);
        // A moment's wait: the service may connect just after the switch was turned on
        if (step != Step.NONE) handler.postDelayed(guide, 600);
    }

    @Override protected void onPause() {
        handler.removeCallbacks(refresh);
        handler.removeCallbacks(guide);
        super.onPause();
    }

    private LinearLayout page(String title, String subtitle) {
        LinearLayout page = column();
        page.setPadding(0, dp(22), 0, dp(22));
        TextView heading = label(title, 27, WHITE);
        heading.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        add(page, heading, 0);
        add(page, label(subtitle, 15, MUTED), 5);
        return page;
    }

    private LinearLayout card(LinearLayout parent) {
        LinearLayout card = column();
        card.setPadding(dp(16), dp(16), dp(16), dp(16));
        card.setBackground(shape(PANEL, 18, EDGE));
        add(parent, card, 18);
        return card;
    }

    private LinearLayout column() {
        LinearLayout layout = new LinearLayout(this);
        layout.setOrientation(LinearLayout.VERTICAL);
        return layout;
    }

    private LinearLayout row() {
        LinearLayout layout = new LinearLayout(this);
        layout.setGravity(Gravity.CENTER_VERTICAL);
        return layout;
    }

    private void add(LinearLayout parent, View view, int margin) {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(-1, -2);
        params.topMargin = dp(margin);
        parent.addView(view, params);
    }

    private EditText numberField(String text, String hint, int maxDigits) {
        EditText field = new EditText(this);
        field.setInputType(InputType.TYPE_CLASS_NUMBER);
        field.setFilters(new InputFilter[]{new InputFilter.LengthFilter(maxDigits)});
        field.setTextColor(WHITE);
        field.setHintTextColor(MUTED);
        field.setGravity(Gravity.CENTER);
        field.setSingleLine(true);
        field.setPadding(dp(10), dp(8), dp(10), dp(8));
        field.setBackground(shape(BG, 12, EDGE));
        field.setText(text);
        field.setHint(hint);
        return field;
    }

    private TextView label(String text, int size, int color) {
        TextView view = new TextView(this);
        view.setText(text);
        view.setTextSize(size);
        view.setTextColor(color);
        return view;
    }

    private Button button(String text, int color, Runnable action) {
        Button view = new Button(this);
        view.setAllCaps(false);
        view.setText(text);
        view.setTextSize(15);
        view.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        view.setTextColor(color == BLUE ? BG : Color.WHITE);
        view.setMinHeight(dp(48));
        view.setMinWidth(0);
        view.setPadding(dp(6), dp(8), dp(6), dp(8));
        view.setBackground(ripple(color, 13, color == PANEL || color == BG ? EDGE : color));
        view.setOnClickListener(v -> action.run());
        return view;
    }

    private GradientDrawable shape(int fill, int radius, int border) {
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(fill);
        shape.setCornerRadius(dp(radius));
        shape.setStroke(dp(1), border);
        return shape;
    }

    private RippleDrawable ripple(int fill, int radius, int border) {
        return new RippleDrawable(ColorStateList.valueOf(0x33ffffff), shape(fill, radius, border), null);
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }
}
