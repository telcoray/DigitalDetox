package org.telcoray.digitaldetox;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import java.time.LocalDateTime;
import org.junit.Test;

public class EmergencyPolicyTest {
    @Test public void strictWindowBoundsAreEightToEighteen() {
        assertFalse(EmergencyPolicy.isStrictHourValid(EmergencyPolicy.UNSET));
        assertFalse(EmergencyPolicy.isStrictHourValid(7));
        assertTrue(EmergencyPolicy.isStrictHourValid(8));
        assertTrue(EmergencyPolicy.isStrictHourValid(16));
        assertFalse(EmergencyPolicy.isStrictHourValid(17));
        assertEquals("08:00 – 10:00", EmergencyPolicy.strictWindowText(8));
        assertEquals("16:00 – 18:00", EmergencyPolicy.strictWindowText(16));
        assertEquals("18:00", EmergencyPolicy.strictEndTimeText(16));
    }

    @Test public void strictWindowMatchesTwoConsecutiveHours() {
        assertFalse(EmergencyPolicy.inStrictWindow(10, LocalDateTime.of(2026, 12, 12, 9, 59)));
        assertTrue(EmergencyPolicy.inStrictWindow(10, LocalDateTime.of(2026, 12, 12, 10, 0)));
        assertTrue(EmergencyPolicy.inStrictWindow(10, LocalDateTime.of(2026, 12, 12, 11, 59)));
        assertFalse(EmergencyPolicy.inStrictWindow(10, LocalDateTime.of(2026, 12, 12, 12, 0)));
        assertFalse(EmergencyPolicy.inStrictWindow(EmergencyPolicy.UNSET, LocalDateTime.of(2026, 12, 12, 10, 30)));
    }

    @Test public void strictWindowCannotBeChangedWhileLockedOrActive() {
        LocalDateTime inside = LocalDateTime.of(2026, 12, 12, 14, 30);
        LocalDateTime outside = LocalDateTime.of(2026, 12, 12, 16, 0);
        assertFalse(EmergencyPolicy.canChangeStrictWindow(14, false, inside));
        assertFalse(EmergencyPolicy.canChangeStrictWindow(14, true, outside));
        assertTrue(EmergencyPolicy.canChangeStrictWindow(14, false, outside));
        assertTrue(EmergencyPolicy.canChangeStrictWindow(EmergencyPolicy.UNSET, false, inside));
    }
}
