package org.telcoray.digitaldetox;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public final class BlockServiceTest {
    private static final String PKG = "org.telcoray.digitaldetox", CLS = PKG + ".BlockService";

    @Test public void findsItAmongTheEnabledServices() {
        assertTrue(BlockService.listed(PKG + "/" + CLS, PKG, CLS));
        assertTrue(BlockService.listed("com.other/.Service:" + PKG + "/.BlockService", PKG, CLS));
    }

    @Test public void offWhenMissingOrOnlySimilar() {
        assertFalse(BlockService.listed(null, PKG, CLS));
        assertFalse(BlockService.listed("", PKG, CLS));
        assertFalse(BlockService.listed("com.other/.BlockService", PKG, CLS));
        assertFalse(BlockService.listed(PKG + "/" + CLS + "2", PKG, CLS));
    }
}
