package org.telcoray.digitaldetox;

/**
 * Drops a Pomodoro started on another device after the phone has been off Wi-Fi for a short grace
 * period (e.g. leaving the house onto mobile data), without interrupting an active lock screen.
 */
final class WifiDropPolicy {
    static final long GRACE_MS = 60_000L;

    private long offlineSince = -1L;

    /**
     * Returns true once the phone has been without a Wi-Fi connection for at least {@link #GRACE_MS}
     * while following a remote Pomodoro and not currently locked.
     */
    boolean shouldDrop(long nowMs, boolean wifiConnected, boolean remotePomodoro, boolean locked) {
        if (!remotePomodoro || wifiConnected) {
            offlineSince = -1L;
            return false;
        }
        if (offlineSince < 0) {
            offlineSince = nowMs;
        }
        if (locked) {
            return false;
        }
        if (nowMs - offlineSince >= GRACE_MS) {
            offlineSince = -1L;
            return true;
        }
        return false;
    }

    void reset() {
        offlineSince = -1L;
    }
}
