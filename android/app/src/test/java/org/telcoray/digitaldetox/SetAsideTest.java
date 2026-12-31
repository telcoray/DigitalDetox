package org.telcoray.digitaldetox;

import static org.junit.Assert.*;

import org.json.JSONObject;
import org.junit.Test;

public class SetAsideTest {
    private static final long MIN = 60_000L;
    private static final String POMODORO = "{\"kind\":\"pomodoro\",\"start\":0,\"paused_at\":600000,\"plan\":{\"work\":50}}";

    private static JSONObject detox(long endsAt) throws Exception {
        return new JSONObject().put("kind", "detox").put("ends_at", endsAt);
    }

    private static JSONObject kept() throws Exception {
        return SetAside.keep(new JSONObject(POMODORO), false, true, 70 * MIN);
    }

    @Test public void comesBackAsItWasAfterTheBreak() throws Exception {
        // Read back from the preferences, as after a restart
        JSONObject kept = new JSONObject(kept().toString());
        assertEquals(SetAside.Next.RESTORE, SetAside.next(kept, detox(70 * MIN), true, false, "detox:" + 70 * MIN, 70 * MIN));
        JSONObject pomodoro = kept.getJSONObject("shared");
        assertEquals(600_000, pomodoro.getLong("paused_at"));
        assertEquals(40 * MIN, Session.phase(pomodoro, 70 * MIN).remaining());
        assertFalse(kept.getBoolean("local"));
        assertTrue(kept.getBoolean("guessed"));
    }

    @Test public void waitsForTheLockToBeginAndEnd() throws Exception {
        assertEquals(SetAside.Next.WAIT, SetAside.next(kept(), detox(70 * MIN), true, false, "", 60 * MIN));
        assertEquals(SetAside.Next.WAIT, SetAside.next(kept(), detox(70 * MIN), true, true, "", 65 * MIN));
        // The lock counts by itself, and may end a moment after the time agreed with other devices
        assertEquals(SetAside.Next.WAIT, SetAside.next(kept(), detox(70 * MIN), true, true, "", 71 * MIN));
    }

    @Test public void comesBackAfterAnEmergencyExit() throws Exception {
        assertEquals(SetAside.Next.RESTORE, SetAside.next(kept(), detox(70 * MIN), true, false, "detox:" + 70 * MIN, 62 * MIN));
    }

    @Test public void somethingNewerWins() throws Exception {
        // A paired device resumed or stopped it, or started a detox, meanwhile
        assertEquals(SetAside.Next.DROP, SetAside.next(kept(), new JSONObject("{\"kind\":\"idle\"}"), false, false, "", 70 * MIN));
        assertEquals(SetAside.Next.DROP, SetAside.next(kept(), detox(70 * MIN), false, true, "", 65 * MIN));
        // Another lock on this phone
        assertEquals(SetAside.Next.DROP, SetAside.next(kept(), detox(90 * MIN), true, false, "", 71 * MIN));
    }
}
