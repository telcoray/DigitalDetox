package org.telcoray.digitaldetox;

import android.accessibilityservice.AccessibilityService;
import android.content.Context;
import android.content.Intent;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;
import android.provider.Settings;
import android.telecom.TelecomManager;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityEvent;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.time.LocalDateTime;

/**
 * The blocking screen, drawn over every app while this phone is locked. It looks like the
 * Windows lock screen: a breathing guide, the countdown, when it unlocks and a calm message.
 * Phone calls remain reachable. Emergency exit is hidden behind 5 taps on the countdown timer,
 * requires a 30-second continuous hold and a 5-second confirmation, is limited to 5 uses per day,
 * and is disabled during the user's chosen 2-hour strict window.
 */
public final class BlockService extends AccessibilityService {
    static BlockService instance;
    private static final int BG = 0xff1a1a2e, EDGE = 0xff34495e, WHITE = 0xffecf0f1, MUTED = 0xffc5d0dc, BLUE = 0xff3498db, RED = 0xffed1d25;
    private static final int REVEAL_TAPS = 5;
    private static final long REVEAL_WINDOW_MS = 3000L;
    private static final long REVEAL_IDLE_MS = 20_000L;
    private static final long HOLD_DURATION_MS = 30_000L;
    private static final long CONFIRM_WINDOW_MS = 5000L;

    private final Handler handler = new Handler(Looper.getMainLooper());
    View overlay;
    TextView title, timer, unlocks, exitInfo;
    HoldButton exitButton;
    String foreground = "";
    /** The app in front, ignoring what only covers it for a moment (keyboard, notification shade, toasts) */
    String app = "";

    private int tapCount;
    private long lastTapAt;
    private boolean exitRevealed;
    private long revealedUntil;
    private long holdStart;
    private long confirmUntil;

    private final Runnable exitTick = new Runnable() {
        @Override public void run() {
            if (overlay == null) return;
            DetoxService s = DetoxService.instance;
            if (s == null || !s.locked()) return;
            long now = SystemClock.elapsedRealtime();
            if (holdStart > 0) {
                PowerManager pm = getSystemService(PowerManager.class);
                if (pm != null && !pm.isInteractive()) {
                    cancelHold();
                } else {
                    long elapsed = now - holdStart;
                    if (elapsed >= HOLD_DURATION_MS) {
                        holdStart = 0;
                        confirmUntil = now + CONFIRM_WINDOW_MS;
                        updateExitUi();
                        handler.postDelayed(this, 100);
                        return;
                    }
                    updateExitUi();
                    handler.postDelayed(this, 100);
                    return;
                }
            }
            if (confirmUntil > 0) {
                if (now >= confirmUntil) {
                    hideExit();
                    return;
                }
                updateExitUi();
                handler.postDelayed(this, 100);
            }
        }
    };

    @Override protected void onServiceConnected() {
        instance = this;
        // Reboot survival: on OEMs like MagicOS where BOOT_COMPLETED can be delayed or restricted,
        // restart DetoxService as soon as Android binds AccessibilityService.
        if (DetoxService.instance == null) {
            var p = getSharedPreferences("session", 0);
            if (p.getBoolean("sync", false) || p.getLong("wallEnd", 0) > System.currentTimeMillis()) {
                try { startForegroundService(new Intent(this, DetoxService.class)); }
                catch (RuntimeException ignored) {}
            }
        }
        refresh();
    }

    @Override public void onAccessibilityEvent(AccessibilityEvent event) {
        if (event.getPackageName() != null) foreground = event.getPackageName().toString();
        if (BreakReminder.navigationApp(foreground)
            || event.isFullScreen() && !"com.android.systemui".equals(foreground) && !keyboard(foreground)) app = foreground;
        DetoxService s = DetoxService.instance;
        if (s != null && s.locked()) {
            if ("com.android.systemui".equals(foreground) && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                performGlobalAction(GLOBAL_ACTION_DISMISS_NOTIFICATION_SHADE);
            } else if (blockedSystemApp(foreground)) {
                performGlobalAction(GLOBAL_ACTION_HOME);
            }
        }
        refresh();
    }

    private boolean keyboard(String pkg) {
        String ime = Settings.Secure.getString(getContentResolver(), Settings.Secure.DEFAULT_INPUT_METHOD);
        return ime != null && ime.startsWith(pkg + "/");
    }

    static boolean blockedSystemApp(String pkg) {
        return "com.android.settings".equals(pkg)
            || "com.hihonor.systemmanager".equals(pkg)
            || "com.huawei.systemmanager".equals(pkg)
            || "com.android.packageinstaller".equals(pkg)
            || "com.google.android.packageinstaller".equals(pkg);
    }

    boolean phone() {
        TelecomManager t = getSystemService(TelecomManager.class);
        String dialer = t == null ? null : t.getDefaultDialerPackage();
        return foreground.equals(dialer)
            || foreground.equals("com.android.phone")
            || foreground.equals("com.android.server.telecom")
            || foreground.equals("com.android.emergency");
    }

    void refresh() {
        DetoxService s = DetoxService.instance;
        if (s == null || !s.locked() || phone()) { remove(); return; }
        if (overlay == null) show(s);
        boolean pomodoro = "pomodoro".equals(s.shared.optString("kind"));
        if (title != null) title.setText(pomodoro ? R.string.lock_title_pomodoro : R.string.lock_title_detox);
        if (timer != null) timer.setText(Session.time(s.remaining()));
        if (unlocks != null) unlocks.setText(getString(R.string.unlocks_at,
            android.text.format.DateFormat.getTimeFormat(this).format(new java.util.Date(System.currentTimeMillis() + s.remaining()))));
        if (exitRevealed && holdStart == 0 && confirmUntil == 0 && SystemClock.elapsedRealtime() >= revealedUntil) {
            hideExit();
        } else if (exitRevealed) {
            updateExitUi();
        }
    }

    private void show(DetoxService s) {
        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(BG);
        LinearLayout middle = new LinearLayout(this);
        middle.setOrientation(LinearLayout.VERTICAL);
        middle.setGravity(Gravity.CENTER_HORIZONTAL);
        middle.setPadding(dp(28), 0, dp(28), 0);
        title = text("", 20, MUTED);
        middle.addView(title);
        middle.addView(new Breathing(this), new LinearLayout.LayoutParams(dp(200), dp(200)) {{ topMargin = dp(28); }});
        timer = text("", 72, WHITE);
        timer.setTypeface(Typeface.create("sans-serif-light", Typeface.NORMAL));
        timer.setFontFeatureSettings("tnum");
        timer.setLetterSpacing(0.02f);
        timer.setOnClickListener(v -> onTimerTap());
        middle.addView(timer, new LinearLayout.LayoutParams(-2, -2) {{ topMargin = dp(24); }});
        unlocks = text("", 16, MUTED);
        middle.addView(unlocks);
        String[] messages = getResources().getStringArray(R.array.calm_messages);
        TextView message = text(messages[new java.util.Random().nextInt(messages.length)], 17, WHITE);
        message.setAlpha(0.85f);
        middle.addView(message, new LinearLayout.LayoutParams(-2, -2) {{ topMargin = dp(28); }});
        root.addView(middle, new FrameLayout.LayoutParams(-1, -2, Gravity.CENTER));

        LinearLayout bottom = new LinearLayout(this);
        bottom.setOrientation(LinearLayout.VERTICAL);
        bottom.setPadding(dp(28), 0, dp(28), dp(40));

        exitInfo = text("", 13, MUTED);
        exitInfo.setVisibility(View.GONE);
        bottom.addView(exitInfo, new LinearLayout.LayoutParams(-1, -2) {{ bottomMargin = dp(8); }});

        exitButton = new HoldButton(this);
        exitButton.setVisibility(View.GONE);
        bottom.addView(exitButton, new LinearLayout.LayoutParams(-1, dp(48)) {{ bottomMargin = dp(10); }});

        Button call = button(getString(R.string.phone_emergency_calls));
        call.setOnClickListener(v -> {
            remove();
            Intent i = new Intent(Intent.ACTION_DIAL).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            try { startActivity(i); } catch (Exception e) { refresh(); }
        });
        bottom.addView(call, new LinearLayout.LayoutParams(-1, dp(48)));
        root.addView(bottom, new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM));

        WindowManager.LayoutParams lp = new WindowManager.LayoutParams(-1, -1,
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN, PixelFormat.OPAQUE);
        lp.gravity = Gravity.TOP;
        try {
            getSystemService(WindowManager.class).addView(root, lp);
            overlay = root;
        } catch (Exception e) {
            s.status = getString(R.string.cannot_show_block, e.getMessage());
        }
    }

    private void onTimerTap() {
        long now = SystemClock.elapsedRealtime();
        if (now - lastTapAt > REVEAL_WINDOW_MS) tapCount = 0;
        lastTapAt = now;
        tapCount++;
        if (tapCount >= REVEAL_TAPS) {
            tapCount = 0;
            exitRevealed = true;
            revealedUntil = now + REVEAL_IDLE_MS;
            updateExitUi();
        }
    }

    private void startHold() {
        if (!exitRevealed || confirmUntil > 0) return;
        DetoxService s = DetoxService.instance;
        if ((s != null && s.noExitLock()) || !EmergencyPolicy.canExit(this, LocalDateTime.now())) {
            updateExitUi();
            return;
        }
        holdStart = SystemClock.elapsedRealtime();
        handler.removeCallbacks(exitTick);
        handler.post(exitTick);
        updateExitUi();
    }

    private void cancelHold() {
        if (holdStart == 0) return;
        holdStart = 0;
        revealedUntil = SystemClock.elapsedRealtime() + REVEAL_IDLE_MS;
        handler.removeCallbacks(exitTick);
        updateExitUi();
    }

    private void confirmExit() {
        DetoxService s = DetoxService.instance;
        long now = SystemClock.elapsedRealtime();
        if (s != null && confirmUntil > 0 && now < confirmUntil) {
            hideExit();
            s.emergency();
        }
    }

    private void hideExit() {
        exitRevealed = false;
        holdStart = 0;
        confirmUntil = 0;
        revealedUntil = 0;
        handler.removeCallbacks(exitTick);
        if (exitInfo != null) exitInfo.setVisibility(View.GONE);
        if (exitButton != null) {
            exitButton.setProgress(0f, false);
            exitButton.setVisibility(View.GONE);
        }
    }

    private void updateExitUi() {
        if (exitInfo == null || exitButton == null || !exitRevealed) return;
        DetoxService s = DetoxService.instance;
        if (s != null && s.noExitLock()) {
            holdStart = 0;
            confirmUntil = 0;
            handler.removeCallbacks(exitTick);
            exitInfo.setText(R.string.emergency_morning_no_exit);
            exitInfo.setTextColor(MUTED);
            exitInfo.setVisibility(View.VISIBLE);
            exitButton.setVisibility(View.GONE);
            return;
        }
        LocalDateTime nowTime = LocalDateTime.now();
        if (EmergencyPolicy.inStrictWindow(this, nowTime)) {
            holdStart = 0;
            confirmUntil = 0;
            handler.removeCallbacks(exitTick);
            String end = EmergencyPolicy.strictEndTimeText(EmergencyPolicy.strictStartHour(this));
            exitInfo.setText(getString(R.string.emergency_strict_active, end));
            exitInfo.setTextColor(MUTED);
            exitInfo.setVisibility(View.VISIBLE);
            exitButton.setVisibility(View.GONE);
            return;
        }
        int remaining = EmergencyPolicy.remainingToday(this, nowTime);
        if (remaining <= 0) {
            holdStart = 0;
            confirmUntil = 0;
            handler.removeCallbacks(exitTick);
            exitInfo.setText(getString(R.string.emergency_limit_reached, EmergencyPolicy.MAX_DAILY_EXITS));
            exitInfo.setTextColor(MUTED);
            exitInfo.setVisibility(View.VISIBLE);
            exitButton.setVisibility(View.GONE);
            return;
        }
        exitInfo.setText(getString(R.string.emergency_exits_left, remaining, EmergencyPolicy.MAX_DAILY_EXITS));
        exitInfo.setTextColor(MUTED);
        exitInfo.setVisibility(View.VISIBLE);
        exitButton.setVisibility(View.VISIBLE);

        long now = SystemClock.elapsedRealtime();
        if (confirmUntil > 0) {
            long leftSec = Math.max(1, (confirmUntil - now + 999) / 1000);
            exitButton.setText(getString(R.string.emergency_confirm_countdown, leftSec));
            exitButton.setTextColor(WHITE);
            exitButton.setProgress(1f, true);
        } else if (holdStart > 0) {
            long elapsed = now - holdStart;
            long leftSec = Math.max(1, (HOLD_DURATION_MS - elapsed + 999) / 1000);
            float progress = Math.min(1f, elapsed / (float) HOLD_DURATION_MS);
            exitButton.setText(getString(R.string.emergency_holding, leftSec));
            exitButton.setTextColor(WHITE);
            exitButton.setProgress(progress, false);
        } else {
            exitButton.setText(getString(R.string.emergency_hold_prompt, HOLD_DURATION_MS / 1000));
            exitButton.setTextColor(MUTED);
            exitButton.setProgress(0f, false);
        }
    }

    private TextView text(String value, int size, int color) {
        TextView v = new TextView(this);
        v.setText(value);
        v.setTextSize(size);
        v.setTextColor(color);
        v.setGravity(Gravity.CENTER);
        return v;
    }

    /** Quiet, outlined: there if needed, not inviting */
    private Button button(String value) {
        Button b = new Button(this);
        b.setText(value);
        b.setAllCaps(false);
        b.setTextSize(15);
        b.setTextColor(MUTED);
        b.setStateListAnimator(null);
        b.setPadding(dp(8), 0, dp(8), 0);
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(BG);
        shape.setCornerRadius(dp(13));
        shape.setStroke(dp(1), EDGE);
        b.setBackground(new RippleDrawable(android.content.res.ColorStateList.valueOf(0x33ffffff), shape, null));
        return b;
    }

    private int dp(int v) { return Math.round(v * getResources().getDisplayMetrics().density); }

    /** Hold-to-exit button with an inline progress fill and narrow confirmation tap. */
    private final class HoldButton extends TextView {
        private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Paint bg = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Paint stroke = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final RectF rect = new RectF();
        private float progress;
        private boolean holdingTouch;

        HoldButton(Context c) {
            super(c);
            setGravity(Gravity.CENTER);
            setTextSize(15);
            setTextColor(MUTED);
            setPadding(dp(8), 0, dp(8), 0);
            bg.setColor(BG);
            stroke.setStyle(Paint.Style.STROKE);
            stroke.setStrokeWidth(dp(1));
            stroke.setColor(EDGE);
        }

        void setProgress(float p, boolean confirmState) {
            progress = p;
            stroke.setColor(confirmState ? RED : (p > 0f ? BLUE : EDGE));
            fill.setColor(confirmState ? 0x55ed1d25 : 0x553498db);
            invalidate();
        }

        @Override protected void onDraw(Canvas canvas) {
            float half = stroke.getStrokeWidth() / 2f;
            float r = dp(13);
            rect.set(half, half, getWidth() - half, getHeight() - half);
            canvas.drawRoundRect(rect, r, r, bg);
            if (progress > 0f) {
                canvas.save();
                canvas.clipRect(0, 0, getWidth() * progress, getHeight());
                canvas.drawRoundRect(rect, r, r, fill);
                canvas.restore();
            }
            canvas.drawRoundRect(rect, r, r, stroke);
            super.onDraw(canvas);
        }

        @Override public boolean performClick() {
            super.performClick();
            confirmExit();
            return true;
        }

        @Override public boolean onTouchEvent(MotionEvent e) {
            int action = e.getActionMasked();
            if (action == MotionEvent.ACTION_DOWN) {
                if (confirmUntil > 0) {
                    holdingTouch = false;
                } else {
                    holdingTouch = true;
                    startHold();
                }
                return true;
            } else if (action == MotionEvent.ACTION_MOVE) {
                if (holdingTouch && !inside(e)) {
                    holdingTouch = false;
                    cancelHold();
                }
                return true;
            } else if (action == MotionEvent.ACTION_UP) {
                if (holdingTouch) {
                    holdingTouch = false;
                    cancelHold();
                } else if (confirmUntil > 0 && inside(e)) {
                    performClick();
                }
                return true;
            } else if (action == MotionEvent.ACTION_CANCEL) {
                holdingTouch = false;
                cancelHold();
                return true;
            }
            return super.onTouchEvent(e);
        }

        private boolean inside(MotionEvent e) {
            return e.getX() >= 0 && e.getX() <= getWidth() && e.getY() >= 0 && e.getY() <= getHeight();
        }
    }

    /**
     * The breathing guide, as on Windows: a circle grows between two fixed rings in 2 s, shrinks
     * in 3 s and rests for 4 s (Buteyko's reduced breathing), at a steady speed.
     */
    static final class Breathing extends View {
        private final Paint ring = new Paint(Paint.ANTI_ALIAS_FLAG), fill = new Paint(Paint.ANTI_ALIAS_FLAG);
        Breathing(Context c) {
            super(c);
            ring.setStyle(Paint.Style.STROKE);
            ring.setStrokeWidth(2 * c.getResources().getDisplayMetrics().density);
            ring.setColor(EDGE);
            fill.setColor(BLUE);
            fill.setAlpha(110);
        }
        @Override protected void onDraw(Canvas canvas) {
            float cx = getWidth() / 2f, cy = getHeight() / 2f, max = Math.min(cx, cy) - ring.getStrokeWidth(), min = max * 0.45f;
            long t = SystemClock.uptimeMillis() % 9000;
            float k = t < 2000 ? t / 2000f : t < 5000 ? 1 - (t - 2000) / 3000f : 0;
            canvas.drawCircle(cx, cy, min + (max - min) * k, fill);
            canvas.drawCircle(cx, cy, max, ring);
            canvas.drawCircle(cx, cy, min, ring);
            postInvalidateOnAnimation();
        }
    }

    void remove() {
        handler.removeCallbacks(exitTick);
        if (overlay != null) {
            try { getSystemService(WindowManager.class).removeView(overlay); } catch (Exception ignored) {}
            overlay = null;
            title = null;
            timer = null;
            unlocks = null;
            exitInfo = null;
            exitButton = null;
            tapCount = 0;
            exitRevealed = false;
            holdStart = 0;
            confirmUntil = 0;
            revealedUntil = 0;
        }
    }

    @Override public void onInterrupt() { remove(); }
    @Override public void onDestroy() {
        // Android may have connected a new one before destroying this one
        if (instance == this) instance = null;
        remove();
        super.onDestroy();
    }

    /** Turned on in Android's settings, whether or not Android has started it (after a restart it may not) */
    static boolean switchedOn(Context c) {
        return listed(Settings.Secure.getString(c.getContentResolver(), Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES),
            c.getPackageName(), BlockService.class.getName());
    }

    /** Pure, for the tests: "package/class" entries separated by ':', the class maybe shortened to ".Class" */
    static boolean listed(String enabled, String pkg, String cls) {
        if (enabled == null) return false;
        for (String entry : enabled.split(":")) {
            if (entry.equals(pkg + "/" + cls)) return true;
            if (cls.startsWith(pkg + ".") && entry.equals(pkg + "/" + cls.substring(pkg.length()))) return true;
        }
        return false;
    }
}
