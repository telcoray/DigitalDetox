package org.telcoray.digitaldetox;

import android.content.Context;
import android.content.SharedPreferences;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import java.util.Set;

/**
 * "Break after 45 minutes" (Schedule tab; 90 on Windows): after 45 minutes of phone use without a 5-minute
 * pause (screen off or locked), a notification offers a 10-minute break on this phone only.
 * "Later" asks again 15 minutes later. Never fires during a detox or an active (unpaused) Pomodoro.
 * A navigation app in front counts as a pause: the phone is guiding a trip, not being used.
 */
final class BreakReminder {
    static final long AT_THE_PHONE_FOR = 45 * 60_000L;
    static final long PAUSE = 5 * 60_000L;
    static final long BREAK = 10 * 60_000L;
    static final long LATER = 15 * 60_000L;
    /** Still navigating this long after leaving the navigation app, e.g. to change song */
    static final long NAVIGATION_GRACE = 5 * 60_000L;

    private static final Set<String> NAVIGATION_APPS = Set.of(
        "com.google.android.apps.maps", "com.waze", "com.here.app.maps", "com.huawei.maps.app",
        "com.sygic.aura", "com.tomtom.gplay.navapp", "com.generalmagic.magicearth",
        "net.osmand", "net.osmand.plus", "app.organicmaps", "com.mapswithme.maps.pro",
        "ru.yandex.yandexmaps", "ru.yandex.yandexnavi");

    static boolean navigationApp(String pkg) { return NAVIGATION_APPS.contains(pkg); }

    private BreakReminder() {}

    private static SharedPreferences prefs(Context c) {
        SharedPreferences p = c.getSharedPreferences("break_reminder", 0);
        // Decided once, the first time it's needed: a later update must not change it
        if (!p.contains("on")) p.edit().putBoolean("on", newInstall(c)).apply();
        return p;
    }

    /** On by default for new installs only: whoever updates and never turned it on keeps it off */
    private static boolean newInstall(Context c) {
        try {
            PackageInfo info = c.getPackageManager().getPackageInfo(c.getPackageName(), 0);
            return newInstall(info.firstInstallTime, info.lastUpdateTime);
        } catch (PackageManager.NameNotFoundException e) {
            return false;
        }
    }

    /** Pure, for the tests: never updated since it was installed */
    static boolean newInstall(long firstInstall, long lastUpdate) { return firstInstall == lastUpdate; }

    static boolean on(Context c) { return prefs(c).getBoolean("on", false); }

    static void setOn(Context c, boolean on) { prefs(c).edit().putBoolean("on", on).apply(); }

    /** "45 min", "1 h 30 min", "2 h" */
    static String hoursAndMinutes(long millis) {
        long minutes = Math.max(0, millis) / 60_000L;
        long h = minutes / 60, m = minutes % 60;
        if (h == 0) return m + " min";
        if (m == 0) return h + " h";
        return h + " h " + m + " min";
    }

    /** Pure state machine tracking continuous active phone use; unit-tested in BreakReminderTest. */
    static final class Tracker {
        private long lastCheck;
        private long usingSince;
        private long inactiveSince;
        private long notBefore;
        private long navigatedAt;

        void reset() {
            usingSince = 0;
            inactiveSince = 0;
            notBefore = 0;
        }

        void snooze(long now) {
            notBefore = now + LATER;
        }

        /**
         * Updates timers for `now` (epoch ms). Returns elapsed continuous-use ms when a break
         * should be offered now, or 0 otherwise. `navigating`: a navigation app is in front.
         */
        long evaluate(long now, boolean enabled, boolean active, boolean navigating, boolean busy, boolean otherNotice) {
            long gap = lastCheck > 0 && now >= lastCheck ? now - lastCheck : 0;
            lastCheck = now;
            if (!enabled || busy) {
                reset();
                return 0;
            }
            // Doze / process sleep gap of at least PAUSE counts as stepping away
            if (gap >= PAUSE) {
                reset();
            }
            if (active && navigating) navigatedAt = now;
            if (!active || navigating) {
                if (usingSince > 0) {
                    if (inactiveSince == 0) inactiveSince = now;
                    if (now - inactiveSince >= PAUSE) reset();
                }
                return 0;
            }
            // Just left the navigation app: ask nothing yet, and let a quick return continue the pause
            if (navigatedAt > 0 && now >= navigatedAt && now - navigatedAt < NAVIGATION_GRACE) return 0;
            // Screen is unlocked and interactive
            inactiveSince = 0;
            if (usingSince == 0) usingSince = now;
            long used = now - usingSince;
            if (used < AT_THE_PHONE_FOR || now < notBefore || otherNotice) return 0;
            return used;
        }
    }
}
