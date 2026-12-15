package org.telcoray.digitaldetox;

import android.content.Context;
import android.content.SharedPreferences;

/**
 * "Break after 90 minutes" (Schedule tab): after 90 minutes of phone use without a 5-minute
 * pause (screen off or locked), a notification offers a 10-minute break on this phone only.
 * "Later" asks again 15 minutes later. Never fires during a detox or a Pomodoro.
 */
final class BreakReminder {
    static final long AT_THE_PHONE_FOR = 90 * 60_000L;
    static final long PAUSE = 5 * 60_000L;
    static final long BREAK = 10 * 60_000L;
    static final long LATER = 15 * 60_000L;

    private BreakReminder() {}

    private static SharedPreferences prefs(Context c) { return c.getSharedPreferences("break_reminder", 0); }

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
         * should be offered now, or 0 otherwise.
         */
        long evaluate(long now, boolean enabled, boolean active, boolean busy, boolean otherNotice) {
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
            if (!active) {
                if (usingSince > 0) {
                    if (inactiveSince == 0) inactiveSince = now;
                    if (now - inactiveSince >= PAUSE) reset();
                }
                return 0;
            }
            // Screen is unlocked and interactive
            inactiveSince = 0;
            if (usingSince == 0) usingSince = now;
            long used = now - usingSince;
            if (used < AT_THE_PHONE_FOR || now < notBefore || otherNotice) return 0;
            return used;
        }
    }
}
