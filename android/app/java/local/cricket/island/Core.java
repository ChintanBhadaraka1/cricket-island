package local.cricket.island;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;

/** The line to the island in Rust (rust/src/platform/android.rs). Nothing here needs Android, so it also runs on a PC. */
final class Core {
    static final int DOWN = 0, MOVE = 1, UP = 2, OUTSIDE = 3, LONG = 4;
    static final int PAUSE = 0, HIDE = 1, OPENED = 2, SCREEN_OFF = 3, SCREEN_ON = 4, END = 5;
    /** No answer of the score services is near this size. */
    private static final int MOST = 12 * 1024 * 1024;

    /** What the island asks of the phone. Everything is called on the island's own thread. */
    interface Phone {
        /** A finished picture (red, green, blue, alpha) and where its window goes. The buffer is only valid now. */
        void frame(ByteBuffer pixels, int x, int y, int width, int height);
        void visible(boolean on);
        void notice(String text, String pause, String hide);
        void open(String url);
        /** The island has a bug and is about to end. */
        void failed(String why);
    }

    static volatile Phone phone;

    private Core() {}

    /** Runs until the island is quit. False: it could not start. */
    static native boolean run(String folder, boolean demo);
    static native void touch(int kind, float x, float y);
    /** The free part of the screen in pixels, its density, dark theme, and the wish for less movement. */
    static native void screen(int width, int height, float density, boolean dark, boolean calm);
    static native void signal(int what);

    // Called by Rust

    static void frame(ByteBuffer pixels, int x, int y, int width, int height) {
        phone.frame(pixels, x, y, width, height);
    }
    static void visible(boolean on) {
        phone.visible(on);
    }
    static void notice(String text, String pause, String hide) {
        phone.notice(text, pause, hide);
    }
    static void failed(String why) {
        phone.failed(why);
    }
    static void open(String url) {
        phone.open(url);
    }

    /** Status (2 bytes), length of Retry-After (1 byte), Retry-After, and the page. Null: no connection. */
    static byte[] fetch(String url, int timeout) {
        long end = System.nanoTime() + timeout * 1_000_000L;
        HttpURLConnection c = null;
        try {
            c = (HttpURLConnection) new URL(url).openConnection();
            c.setConnectTimeout(timeout);
            c.setReadTimeout(timeout);
            c.setUseCaches(false);
            c.setRequestProperty("User-Agent", "CricketIsland-Android");
            int status = c.getResponseCode();
            String retry = c.getHeaderField("Retry-After");
            byte[] later = (retry == null || retry.length() > 200 ? "" : retry).getBytes(StandardCharsets.UTF_8);
            ByteArrayOutputStream all = new ByteArrayOutputStream(64 * 1024);
            all.write(status >> 8);
            all.write(status);
            all.write(later.length);
            all.write(later, 0, later.length);
            try (InputStream in = status >= 400 ? c.getErrorStream() : c.getInputStream()) {
                byte[] part = new byte[16 * 1024];
                for (int n; in != null && (n = in.read(part)) > 0; ) {
                    all.write(part, 0, n);
                    if (all.size() > MOST || System.nanoTime() > end) return null;
                }
            }
            return all.toByteArray();
        } catch (Exception e) {
            return null;
        } finally {
            if (c != null) c.disconnect();
        }
    }
}
