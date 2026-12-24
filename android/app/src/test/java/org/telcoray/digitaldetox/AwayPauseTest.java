package org.telcoray.digitaldetox;

import static org.junit.Assert.*;

import org.json.JSONObject;
import org.junit.Test;

public class AwayPauseTest {
    private static final long MIN = 60_000L;

    private static JSONObject pomodoro(String more) throws Exception {
        return new JSONObject("{\"kind\":\"pomodoro\",\"start\":0" + more + "}");
    }

    @Test public void focusStopsWhenTheScreenGoesOff() throws Exception {
        assertEquals(10 * MIN, AwayPause.pauseAt(pomodoro(""), 10 * MIN, 10 * MIN));
        // Noticed only hours later, after the phone slept
        assertEquals(10 * MIN, AwayPause.pauseAt(pomodoro(""), 10 * MIN, 300 * MIN));
    }

    @Test public void aBreakGoesOnAndTheNextFocusWaits() throws Exception {
        assertEquals(-1, AwayPause.pauseAt(pomodoro(""), 26 * MIN, 29 * MIN));
        assertEquals(30 * MIN, AwayPause.pauseAt(pomodoro(""), 26 * MIN, 30 * MIN));
        JSONObject paused = AwayPause.paused(pomodoro(""), 30 * MIN);
        Session.Phase p = Session.phase(paused, 300 * MIN);
        assertEquals(25 * MIN, p.remaining());
        assertEquals(2, p.round());
        assertFalse(p.locked());
    }

    @Test public void nothingToPause() throws Exception {
        assertEquals(-1, AwayPause.pauseAt(new JSONObject("{\"kind\":\"idle\"}"), 0, MIN));
        assertEquals(-1, AwayPause.pauseAt(new JSONObject("{\"kind\":\"detox\",\"ends_at\":600000}"), 0, MIN));
        // Paused by hand: stays as it is
        assertEquals(-1, AwayPause.pauseAt(pomodoro(",\"paused_at\":1000"), 10 * MIN, 20 * MIN));
        // The last round's break ends it
        assertEquals(-1, AwayPause.pauseAt(pomodoro(",\"plan\":{\"total\":1}"), 26 * MIN, 40 * MIN));
    }

    @Test public void startedWhileTheScreenWasOff() throws Exception {
        assertEquals(0, AwayPause.pauseAt(pomodoro(""), -5 * MIN, MIN));
    }

    @Test public void goesOnFromWhereItStopped() throws Exception {
        JSONObject paused = AwayPause.paused(pomodoro(",\"plan\":{\"work\":50}"), 10 * MIN);
        JSONObject resumed = AwayPause.resumed(paused, 100 * MIN);
        assertFalse(resumed.has("paused_at"));
        assertEquals(40 * MIN, Session.phase(resumed, 100 * MIN).remaining());
        assertEquals(39 * MIN, Session.phase(resumed, 101 * MIN).remaining());
    }

    @Test public void otherDevicesAreNotStopped() {
        assertTrue(AwayPause.mayPause(true, false, true));
        assertTrue(AwayPause.mayPause(false, true, false));
        assertFalse(AwayPause.mayPause(false, true, true));
        assertFalse(AwayPause.mayPause(false, false, false));
    }
}
