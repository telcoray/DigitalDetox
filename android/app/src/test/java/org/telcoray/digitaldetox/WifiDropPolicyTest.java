package org.telcoray.digitaldetox;

import org.junit.Test;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

public final class WifiDropPolicyTest {
    @Test
    public void dropsRemotePomodoroAfterGracePeriodOffWifi() {
        WifiDropPolicy policy = new WifiDropPolicy();
        long t = 10_000L;

        assertFalse(policy.shouldDrop(t, true, true, true, false));
        // Wi-Fi stays enabled in Settings, but loses connection at t + 1s
        assertFalse(policy.shouldDrop(t + 1_000L, true, false, true, false));
        assertFalse(policy.shouldDrop(t + 60_999L, true, false, true, false));
        assertTrue(policy.shouldDrop(t + 61_000L, true, false, true, false));
    }

    @Test
    public void briefWifiGlitchDoesNotDrop() {
        WifiDropPolicy policy = new WifiDropPolicy();
        assertFalse(policy.shouldDrop(1_000L, true, false, true, false));
        assertFalse(policy.shouldDrop(30_000L, true, false, true, false));
        // Wi-Fi comes back before 60 s
        assertFalse(policy.shouldDrop(35_000L, true, true, true, false));
        // Drops again: timer restarts from scratch
        assertFalse(policy.shouldDrop(40_000L, true, false, true, false));
        assertFalse(policy.shouldDrop(99_999L, true, false, true, false));
        assertTrue(policy.shouldDrop(100_000L, true, false, true, false));
    }

    @Test
    public void neverDropsWhenWifiSwitchIsTurnedOff() {
        WifiDropPolicy policy = new WifiDropPolicy();
        // Turning Wi-Fi off in Settings (or airplane mode) must not act as a bypass
        assertFalse(policy.shouldDrop(1_000L, false, false, true, false));
        assertFalse(policy.shouldDrop(120_000L, false, false, true, false));
        // Turning it off mid-grace-period also resets the timer
        assertFalse(policy.shouldDrop(130_000L, true, false, true, false));
        assertFalse(policy.shouldDrop(170_000L, false, false, true, false));
        assertFalse(policy.shouldDrop(195_000L, true, false, true, false));
        assertFalse(policy.shouldDrop(254_999L, true, false, true, false));
        assertTrue(policy.shouldDrop(255_000L, true, false, true, false));
    }

    @Test
    public void neverDropsLocalPomodoroOrIdle() {
        WifiDropPolicy policy = new WifiDropPolicy();
        assertFalse(policy.shouldDrop(0L, true, false, false, false));
        assertFalse(policy.shouldDrop(120_000L, true, false, false, false));
    }

    @Test
    public void waitsUntilActiveLockEndsBeforeDropping() {
        WifiDropPolicy policy = new WifiDropPolicy();
        // Wi-Fi drops while locked in a break
        assertFalse(policy.shouldDrop(1_000L, true, false, true, true));
        assertFalse(policy.shouldDrop(90_000L, true, false, true, true));
        // As soon as the break ends, it drops immediately without waiting another 60 s
        assertTrue(policy.shouldDrop(91_000L, true, false, true, false));
    }
}
