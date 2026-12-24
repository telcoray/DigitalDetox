package org.telcoray.digitaldetox;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * A Pomodoro counts only the time one of your devices is really used: with this phone's screen off
 * or locked (even if music is playing) and no other device in use, the focus time stops, and the
 * first device used again resumes it ("away" marks such a pause). Breaks aren't paused. One paused
 * by hand stays paused. See DetoxService.checkAway, and lock_action in src/pomodoro.rs for Windows.
 */
final class AwayPause {
    private AwayPause() {}

    /** Another device in use keeps a shared Pomodoro going, not one that's only on this phone */
    static boolean mayPause(boolean local, boolean othersInUse) {
        return local || !othersInUse;
    }

    /**
     * When the focus time stopped, for a phone not in use since `awaySince`: at that moment, or at
     * the end of the break going on then. -1 if there's nothing to pause (yet). The phone may have
     * slept meanwhile, so `now` can be much later.
     */
    static long pauseAt(JSONObject shared, long awaySince, long now) {
        if (!shared.optString("kind").equals("pomodoro") || shared.has("paused_at")) return -1;
        long at = Math.max(awaySince, shared.optLong("start"));
        Session.Phase phase = Session.phase(shared, at);
        if (phase.locked()) {
            at += phase.remaining();
            phase = Session.phase(shared, at);
        }
        return at <= now && !phase.key().equals("done") ? at : -1;
    }

    static JSONObject paused(JSONObject shared, long at) throws JSONException {
        return new JSONObject(shared.toString()).put("paused_at", at).put("away", true);
    }

    /** Goes on from where it stopped, with the same plan */
    static JSONObject resumed(JSONObject shared, long now) throws JSONException {
        JSONObject s = new JSONObject(shared.toString());
        long stopped = Math.max(0, now - s.optLong("paused_at"));
        s.remove("paused_at");
        s.remove("away");
        return s.put("start", s.optLong("start") + stopped);
    }
}
