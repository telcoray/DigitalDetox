package org.telcoray.digitaldetox;

import android.content.Context;
import android.content.SharedPreferences;
import java.time.LocalDateTime;
import java.util.Locale;

/**
 * Rules for the Android emergency exit:
 * - At most 5 emergency exits per day (day starts at 05:00, like MorningLock).
 * - A user-chosen 2-hour consecutive strict window between 08:00 and 18:00 during which
 *   no emergency exit is available at all.
 */
final class EmergencyPolicy {
    static final int MAX_DAILY_EXITS = 5;
    static final int STRICT_MIN_START_HOUR = 8;
    static final int STRICT_MAX_START_HOUR = 16; // 16:00–18:00
    static final int STRICT_DURATION_HOURS = 2;
    static final int UNSET = -1;

    private EmergencyPolicy() {}

    private static SharedPreferences prefs(Context c) {
        return c.getSharedPreferences("emergency", 0);
    }

    static int usedToday(Context c, LocalDateTime now) {
        SharedPreferences p = prefs(c);
        return usedToday(p.getString("exit_day", ""), p.getInt("exit_count", 0), now);
    }

    static int usedToday(String savedDay, int savedCount, LocalDateTime now) {
        if (!MorningLock.day(now).toString().equals(savedDay)) return 0;
        return Math.max(0, savedCount);
    }

    static int remainingToday(Context c, LocalDateTime now) {
        return remainingToday(prefs(c).getString("exit_day", ""), prefs(c).getInt("exit_count", 0), now);
    }

    static int remainingToday(String savedDay, int savedCount, LocalDateTime now) {
        return Math.max(0, MAX_DAILY_EXITS - usedToday(savedDay, savedCount, now));
    }

    static void recordExit(Context c, LocalDateTime now) {
        String today = MorningLock.day(now).toString();
        int next = usedToday(c, now) + 1;
        prefs(c).edit().putString("exit_day", today).putInt("exit_count", next).commit();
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
