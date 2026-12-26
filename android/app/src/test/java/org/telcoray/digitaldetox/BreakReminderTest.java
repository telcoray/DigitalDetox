package org.telcoray.digitaldetox;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public final class BreakReminderTest {
    @Test public void onByDefaultOnlyForNewInstalls() {
        assertTrue(BreakReminder.newInstall(1_000L, 1_000L));
        assertFalse(BreakReminder.newInstall(1_000L, 2_000L));
    }

    private static long min(long m) { return m * 60_000L; }

    @Test public void formatsHoursAndMinutes() {
        assertEquals("45 min", BreakReminder.hoursAndMinutes(min(45)));
        assertEquals("1 h 30 min", BreakReminder.hoursAndMinutes(min(90) + 59_000L));
        assertEquals("2 h", BreakReminder.hoursAndMinutes(min(120)));
    }

    @Test public void offersBreakAfter90MinutesAndSnoozesOnLater() {
        BreakReminder.Tracker t = new BreakReminder.Tracker();
        long now = min(1000);
        for (int i = 0; i < 90; i++) {
            assertEquals(0, t.evaluate(now + min(i), true, true, false, false, false));
        }
        assertEquals(min(90), t.evaluate(now + min(90), true, true, false, false, false));
        t.snooze(now + min(90));
        for (int i = 91; i < 105; i++) {
            assertEquals(0, t.evaluate(now + min(i), true, true, false, false, false));
        }
        assertEquals(min(105), t.evaluate(now + min(105), true, true, false, false, false));
    }

    @Test public void shortScreenOffDoesNotResetButFiveMinutesDoes() {
        BreakReminder.Tracker t = new BreakReminder.Tracker();
        long now = min(1000);
        for (int i = 0; i <= 50; i++) {
            t.evaluate(now + min(i), true, true, false, false, false);
        }
        // 3 minutes with screen off: should NOT reset
        for (int i = 51; i <= 53; i++) {
            assertEquals(0, t.evaluate(now + min(i), true, false, false, false, false));
        }
        for (int i = 54; i < 90; i++) {
            assertEquals(0, t.evaluate(now + min(i), true, true, false, false, false));
        }
        assertTrue(t.evaluate(now + min(90), true, true, false, false, false) >= min(90));

        // 5 minutes with screen off: resets counter
        long pauseStart = now + min(91);
        for (int i = 0; i <= 5; i++) {
            assertEquals(0, t.evaluate(pauseStart + min(i), true, false, false, false, false));
        }
        assertEquals(0, t.evaluate(pauseStart + min(6), true, true, false, false, false));
    }

    @Test public void pomodoroOrOtherNoticeBehavior() {
        BreakReminder.Tracker t = new BreakReminder.Tracker();
        long now = min(1000);
        for (int i = 0; i < 90; i++) {
            t.evaluate(now + min(i), true, true, false, false, false);
        }
        // Another notification defers without resetting
        assertEquals(0, t.evaluate(now + min(90), true, true, false, false, true));
        assertEquals(min(91), t.evaluate(now + min(91), true, true, false, false, false));
        // Running Pomodoro (`busy = true`) resets
        assertEquals(0, t.evaluate(now + min(92), true, true, false, true, false));
        assertEquals(0, t.evaluate(now + min(93), true, true, false, false, false));
    }

    @Test public void navigationAppsAreRecognised() {
        assertTrue(BreakReminder.navigationApp("com.google.android.apps.maps"));
        assertTrue(BreakReminder.navigationApp("com.waze"));
        assertFalse(BreakReminder.navigationApp("com.spotify.music"));
        assertFalse(BreakReminder.navigationApp(""));
    }

    @Test public void navigatingNeverOffersABreakEvenWhenChangingSong() {
        BreakReminder.Tracker t = new BreakReminder.Tracker();
        long now = min(1000);
        // Three hours of driving, one minute in the music app every four
        for (int i = 0; i <= 180; i++) {
            assertEquals(0, t.evaluate(now + min(i), true, true, i % 4 != 3, false, false));
        }
        // Counting starts again only once the grace after the trip is over
        for (int i = 181; i < 275; i++) {
            assertEquals(0, t.evaluate(now + min(i), true, true, false, false, false));
        }
        assertEquals(min(90), t.evaluate(now + min(275), true, true, false, false, false));
    }

    @Test public void aTripStartedAfterLongUseIsNotInterrupted() {
        BreakReminder.Tracker t = new BreakReminder.Tracker();
        long now = min(1000);
        for (int i = 0; i < 89; i++) t.evaluate(now + min(i), true, true, false, false, false);
        assertEquals(0, t.evaluate(now + min(89), true, true, true, false, false));
        assertEquals(0, t.evaluate(now + min(91), true, true, false, false, false));
        assertEquals(0, t.evaluate(now + min(92), true, true, true, false, false));
    }

    @Test public void aGlanceAtTheMapDoesNotResetTheCount() {
        BreakReminder.Tracker t = new BreakReminder.Tracker();
        long now = min(1000);
        for (int i = 0; i < 100; i++) {
            long used = t.evaluate(now + min(i), true, true, i == 50, false, false);
            assertEquals(i >= 90 ? min(i) : 0, used);
        }
    }
}
