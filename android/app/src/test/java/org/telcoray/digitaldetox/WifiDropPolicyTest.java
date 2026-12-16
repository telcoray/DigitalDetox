package org.telcoray.digitaldetox;

import org.junit.Test;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

public final class WifiDropPolicyTest {
    @Test
    public void dropsRemotePomodoroAfterGracePeriodOffWifi() {
        WifiDropPolicy policy = new WifiDropPolicy();
        long t = 10_000L;

        assertFalse(policy.shouldDrop(t, true, true, false));
        // Wi-Fi drops at t + 1s
        assertFalse(policy.shouldDrop(t + 1_000L, false, true, false));
        assertFalse(policy.shouldDrop(t + 60_999L, false, true, false));
        assertTrue(policy.shouldDrop(t + 61_000L, false, true, false));
    }

    @Test
    public void briefWifiGlitchDoesNotDrop() {
        WifiDropPolicy policy = new WifiDropPolicy();
        assertFalse(policy.shouldDrop(1_000L, false, true, false));
        assertFalse(policy.shouldDrop(30_000L, false, true, false));
        // Wi-Fi comes back before 60 s
        assertFalse(policy.shouldDrop(35_000L, true, true, false));
        // Drops again: timer restarts from scratch
        assertFalse(policy.shouldDrop(40_000L, false, true, false));
        assertFalse(policy.shouldDrop(99_999L, false, true, false));
        assertTrue(policy.shouldDrop(100_000L, false, true, false));
    }

    @Test
    public void neverDropsLocalPomodoroOrIdle() {
        WifiDropPolicy policy = new WifiDropPolicy();
        assertFalse(policy.shouldDrop(0L, false, false, false));
        assertFalse(policy.shouldDrop(120_000L, false, false, false));
    }

    @Test
    public void waitsUntilActiveLockEndsBeforeDropping() {
        WifiDropPolicy policy = new WifiDropPolicy();
        // Wi-Fi drops while locked in a break
        assertFalse(policy.shouldDrop(1_000L, false, true, true));
        assertFalse(policy.shouldDrop(90_000L, false, true, true));
        // As soon as the break ends, it drops immediately without waiting another 60 s
        assertTrue(policy.shouldDrop(91_000L, false, true, false));
    }
}
