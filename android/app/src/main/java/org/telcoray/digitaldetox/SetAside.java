package org.telcoray.digitaldetox;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * A paused Pomodoro kept while the break offered by BreakReminder locks this phone, and put back,
 * still paused, when the lock is over (on Windows the two run side by side). Anything newer from a
 * paired device wins. See DetoxService.takeBreak.
 */
final class SetAside {
    enum Next { WAIT, RESTORE, DROP }

    private SetAside() {}

    static JSONObject keep(JSONObject pomodoro, boolean local, boolean guessed, long breakEnds) throws JSONException {
        return new JSONObject().put("shared", new JSONObject(pomodoro.toString()))
            .put("local", local).put("guessed", guessed).put("ends_at", breakEnds);
    }

    /** `shared`, `local` and `escaped` are the service's current ones, `locked` whether the lock is on */
    static Next next(JSONObject kept, JSONObject shared, boolean local, boolean locked, String escaped, long now) {
        boolean sameBreak = local && shared.optString("kind").equals("detox")
            && shared.optLong("ends_at") == kept.optLong("ends_at");
        if (!sameBreak) return Next.DROP;
        // Not locked yet: the lock begins on the service's next tick
        Session.Phase phase = Session.phase(shared, now);
        if (locked || (phase.locked() && !phase.key().equals(escaped))) return Next.WAIT;
        return Next.RESTORE;
    }
}
