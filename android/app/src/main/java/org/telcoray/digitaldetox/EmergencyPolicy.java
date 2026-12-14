package org.telcoray.digitaldetox;

import android.content.Context;
import android.content.SharedPreferences;
import java.time.LocalDateTime;
import java.util.Locale;

/**
 * Rules for the Android emergency exit:
 * - At most 7 emergency exits per day among all paired devices (day starts at 05:00, like
 *   MorningLock), counted by DetoxService and shared through Sync.
 * - A user-chosen 2-hour consecutive strict window between 08:00 and 18:00 during which
 *   no emergency exit is available at all.
 */
final class EmergencyPolicy {
    static final int MAX_DAILY_EXITS = Session.EXITS_PER_DAY;
    static final int STRICT_MIN_START_HOUR = 8;
    static final int STRICT_MAX_START_HOUR = 16; // 16:00–18:00
    static final int STRICT_DURATION_HOURS = 2;
    static final int UNSET = -1;

    private EmergencyPolicy() {}

    private static SharedPreferences prefs(Context c) {
        return c.getSharedPreferences("emergency", 0);
    }

    /**
     * Exits left today among all paired devices, from the list DetoxService keeps and shares
     * through Sync (the same count as on Windows, see src/sync/protocol.rs)
     */
    static int remainingToday(Context c, LocalDateTime now) {
        org.json.JSONArray exits;
        try { exits = new org.json.JSONArray(c.getSharedPreferences("session", 0).getString("exits", "[]")); }
        catch (org.json.JSONException e) { exits = new org.json.JSONArray(); }
        return Session.exitsLeft(exits, MorningLock.dayStart(now));
    }

    static int strictStartHour(Context c) {
        int hour = prefs(c).getInt("strict_start_hour", UNSET);
        return isStrictHourValid(hour) ? hour : UNSET;
    }

    static boolean hasStrictWindow(Context c) {
        return isStrictHourValid(strictStartHour(c));
    }

    static boolean setStrictStartHour(Context c, int startHour) {
        if (!isStrictHourValid(startHour)) return false;
        prefs(c).edit().putInt("strict_start_hour", startHour).apply();
        return true;
    }

    static boolean isStrictHourValid(int startHour) {
        return startHour >= STRICT_MIN_START_HOUR && startHour <= STRICT_MAX_START_HOUR;
    }

    static boolean inStrictWindow(Context c, LocalDateTime now) {
        return inStrictWindow(strictStartHour(c), now);
    }

    /** Pure, for tests: true when `now` falls inside [startHour:00, (startHour + 2):00). */
    static boolean inStrictWindow(int startHour, LocalDateTime now) {
        if (!isStrictHourValid(startHour)) return false;
        int hour = now.getHour();
        return hour >= startHour && hour < startHour + STRICT_DURATION_HOURS;
    }

    static boolean canChangeStrictWindow(int currentStartHour, boolean locked, LocalDateTime now) {
        return !locked && !inStrictWindow(currentStartHour, now);
    }

    static boolean canChangeStrictWindow(Context c, boolean locked, LocalDateTime now) {
        return canChangeStrictWindow(strictStartHour(c), locked, now);
    }

    static boolean canExit(Context c, LocalDateTime now) {
        return !inStrictWindow(c, now) && remainingToday(c, now) > 0;
    }

    static String strictWindowText(int startHour) {
        if (!isStrictHourValid(startHour)) return "";
        return String.format(Locale.ROOT, "%02d:00 – %02d:00", startHour, startHour + STRICT_DURATION_HOURS);
    }

    static String strictEndTimeText(int startHour) {
        if (!isStrictHourValid(startHour)) return "";
        return String.format(Locale.ROOT, "%02d:00", startHour + STRICT_DURATION_HOURS);
    }
}
