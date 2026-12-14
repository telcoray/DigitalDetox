package org.telcoray.digitaldetox;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public final class UpdaterTest {
    @Test public void comparesSemverTags() {
        assertTrue(Updater.isNewer("v2.12.0", "2.11.0"));
        assertTrue(Updater.isNewer("v3.0.0", "2.11.0"));
        assertTrue(Updater.isNewer("2.11.1", "2.11.0"));
        assertFalse(Updater.isNewer("v2.11.0", "2.11.0"));
        assertFalse(Updater.isNewer("v2.10.9", "2.11.0"));
        assertFalse(Updater.isNewer("v2.12.0-beta.1", "2.11.0"));
    }

    @Test public void trustsOnlyGithubHttpsUrls() {
        assertTrue(Updater.isTrustedUrl("https://github.com/telcoray/DigitalDetox/releases/download/v2.12.0/app.apk"));
        assertTrue(Updater.isTrustedUrl("https://objects.githubusercontent.com/abc/app.apk"));
        assertFalse(Updater.isTrustedUrl("http://github.com/telcoray/DigitalDetox/app.apk"));
        assertFalse(Updater.isTrustedUrl("https://evil.example.com/app.apk"));
    }
}
