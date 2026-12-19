package org.telcoray.digitaldetox;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URI;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Checks GitHub Releases for a newer signed APK and streams it into Android's PackageInstaller.
 * Uses only the Android SDK (no AndroidX / FileProvider needed).
 */
final class Updater {
    static final String ACTION_INSTALL_RESULT = "org.telcoray.digitaldetox.INSTALL_RESULT";
    private static final String RELEASES_URL = "https://api.github.com/repos/telcoray/DigitalDetox/releases/latest";

    record Info(String version, String notes, String apkUrl) {}

    private Updater() {}

    /** Pure version comparison, unit-tested in UpdaterTest */
    static boolean isNewer(String latestTag, String currentVersion) {
        int[] a = parseVersion(latestTag);
        int[] b = parseVersion(currentVersion);
        if (a == null || b == null) return false;
        for (int i = 0; i < 3; i++) {
            if (a[i] != b[i]) return a[i] > b[i];
        }
        return false;
    }

    static int[] parseVersion(String text) {
        if (text == null) return null;
        String clean = text.trim();
        if (clean.startsWith("v") || clean.startsWith("V")) clean = clean.substring(1);
        if (clean.contains("-")) return null;
        String[] parts = clean.split("\\.");
        if (parts.length != 3) return null;
        try {
            return new int[]{Integer.parseInt(parts[0]), Integer.parseInt(parts[1]), Integer.parseInt(parts[2])};
        } catch (NumberFormatException e) {
            return null;
        }
    }

    static boolean versionMatches(String savedTag, String currentVersion) {
        int[] a = parseVersion(savedTag);
        int[] b = parseVersion(currentVersion);
        return a != null && b != null && a[0] == b[0] && a[1] == b[1] && a[2] == b[2];
    }

    /** Turns GitHub Release Markdown into clean plain-text bullets for the post-update changelog card */
    static String formatNotes(String raw) {
        if (raw == null || raw.isEmpty()) return "";
        StringBuilder out = new StringBuilder();
        for (String line : raw.split("\r?\n")) {
            String trimmed = line.trim();
            if (trimmed.isEmpty() || trimmed.startsWith("#")) continue;
            if (trimmed.startsWith("- ") || trimmed.startsWith("* ")) {
                trimmed = "• " + trimmed.substring(2);
            }
            trimmed = trimmed.replace("**", "").replace("`", "");
            if (out.length() > 0) out.append('\n');
            out.append(trimmed);
        }
        return out.toString();
    }

    static boolean isTrustedUrl(String url) {
        try {
            URI uri = URI.create(url);
            String host = uri.getHost();
            return "https".equalsIgnoreCase(uri.getScheme())
                && host != null
                && (host.equals("github.com") || host.endsWith(".githubusercontent.com"));
        } catch (Exception e) {
            return false;
        }
    }

    /** Blocking network check; call from a background thread */
    static Info checkLatest(String currentVersion) {
        try {
            HttpURLConnection conn = open(RELEASES_URL, currentVersion);
            if (conn.getResponseCode() != 200) return null;
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            try (InputStream in = conn.getInputStream()) {
                byte[] buf = new byte[8192];
                int n;
                while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            } finally {
                conn.disconnect();
            }
            JSONObject rel = new JSONObject(new String(out.toByteArray(), StandardCharsets.UTF_8));
            String tag = rel.optString("tag_name", "");
            if (!isNewer(tag, currentVersion)) return null;
            JSONArray assets = rel.optJSONArray("assets");
            if (assets == null) return null;
            String notes = formatNotes(rel.optString("body", ""));
            for (int i = 0; i < assets.length(); i++) {
                JSONObject a = assets.getJSONObject(i);
                String name = a.optString("name", "");
                String url = a.optString("browser_download_url", "");
                if (name.endsWith(".apk") && isTrustedUrl(url)) {
                    return new Info(tag, notes, url);
                }
            }
        } catch (Exception ignored) {
            // Offline or GitHub unreachable: stay quiet
        }
        return null;
    }

    /** Downloads the APK and commits a PackageInstaller session whose result goes to MainActivity */
    static void downloadAndInstall(Context context, Info info, String currentVersion) throws IOException {
        if (!isTrustedUrl(info.apkUrl())) throw new IOException("Untrusted download URL");
        PackageInstaller installer = context.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        int sessionId = installer.createSession(params);
        try (PackageInstaller.Session session = installer.openSession(sessionId)) {
            HttpURLConnection conn = open(info.apkUrl(), currentVersion);
            try {
                int code = conn.getResponseCode();
                if (code != 200) throw new IOException("HTTP " + code);
                try (InputStream in = conn.getInputStream();
                     OutputStream out = session.openWrite("update.apk", 0, -1)) {
                    byte[] buf = new byte[32 * 1024];
                    int n;
                    while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                    session.fsync(out);
                }
            } finally {
                conn.disconnect();
            }
            Intent callback = new Intent(context, MainActivity.class)
                .setAction(ACTION_INSTALL_RESULT)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
            PendingIntent pi = PendingIntent.getActivity(
                context, sessionId, callback, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_MUTABLE);
            session.commit(pi.getIntentSender());
        } catch (IOException | RuntimeException e) {
            installer.abandonSession(sessionId);
            throw e;
        }
    }

    private static HttpURLConnection open(String url, String currentVersion) throws IOException {
        HttpURLConnection conn = (HttpURLConnection) new URL(url).openConnection();
        conn.setInstanceFollowRedirects(true);
        conn.setConnectTimeout(10_000);
        conn.setReadTimeout(30_000);
        conn.setRequestProperty("User-Agent", "DigitalDetox-Android/" + currentVersion);
        return conn;
    }
}
