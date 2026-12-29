package local.cricket.island;

import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.BooleanSupplier;
import javax.imageio.ImageIO;

/** Runs the Android library on a PC, with a made-up phone: java -cp ... local.cricket.island.Try <library> <pictures> */
final class Try implements Core.Phone {
    static volatile BufferedImage last;
    static volatile int[] place = new int[4];
    static volatile String text = "", pause = "", hide = "", url = "";
    static volatile boolean shown;
    static final AtomicInteger frames = new AtomicInteger();
    static final float DENSITY = 2.75f;
    static File out;

    public void frame(ByteBuffer b, int x, int y, int w, int h) {
        BufferedImage i = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB_PRE);
        int[] px = new int[w * h];
        for (int n = 0; n < px.length; n++) {
            int r = b.get(n * 4) & 255, g = b.get(n * 4 + 1) & 255, l = b.get(n * 4 + 2) & 255, a = b.get(n * 4 + 3) & 255;
            px[n] = a << 24 | r << 16 | g << 8 | l;
        }
        i.getRaster().setDataElements(0, 0, w, h, px);
        place = new int[] {x, y, w, h};
        last = i;
        frames.incrementAndGet();
    }
    public void visible(boolean on) { shown = on; }
    public void notice(String t, String p, String h) { text = t; pause = p; hide = h; }
    public void open(String u) { url = u; }
    public void failed(String why) { System.out.println("FAILED: " + why); }

    static void check(String what, boolean ok) {
        System.out.println((ok ? "ok: " : "FAILED: ") + what);
        if (!ok) {
            System.out.println("text=" + text + " pause=" + pause + " hide=" + hide + " window=" + java.util.Arrays.toString(place));
            Runtime.getRuntime().halt(1);
        }
    }
    static boolean until(BooleanSupplier done, int ms) throws Exception {
        for (long end = System.currentTimeMillis() + ms; System.currentTimeMillis() < end; Thread.sleep(20))
            if (done.getAsBoolean()) return true;
        return done.getAsBoolean();
    }
    /** The window on a phone with a colourful app behind it */
    static void picture(String name) throws Exception {
        BufferedImage page = new BufferedImage(1080, 1200, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < 1200; y++)
            for (int x = 0; x < 1080; x++) page.setRGB(x, y, (y / 60 + x / 90) % 2 == 0 ? 0xdfe6ee : 0xc5d3e4);
        page.getGraphics().drawImage(last, place[0], place[1], null);
        ImageIO.write(page, "png", new File(out, name + ".png"));
    }
    static void tap(double x, double y) throws Exception {
        float px = (float) (place[2] * x), py = (float) (place[3] * y);
        Core.touch(Core.DOWN, px, py);
        Thread.sleep(60);
        Core.touch(Core.UP, px, py);
    }
    static boolean card() { return place[3] > 700; }
    static boolean pill() { return place[3] < 180; }

    public static void main(String[] a) throws Exception {
        System.load(new File(a[0]).getAbsolutePath());
        out = new File(a[1]);
        out.mkdirs();
        Path folder = Files.createTempDirectory("island");
        Core.phone = new Try();
        Core.screen(1080, 2200, DENSITY, true, false);
        boolean[] ended = new boolean[2];
        Thread island = new Thread(() -> { ended[0] = Core.run(folder.toString(), true); ended[1] = true; }, "island");
        island.start();

        check("the pill shows up", until(() -> shown && last != null && pill() && text.matches("(?s).*\\d+/\\d+.*\n\\d+/\\d+"), 15000));
        Thread.sleep(900);
        picture("pill");
        check("it is in the middle at the top: " + place[0] + ", " + place[1], Math.abs(place[0] * 2 + place[2] - 1080) <= 1 && place[1] == 0);
        check("it fits on the screen", place[2] <= 1080);
        Core.signal(Core.PAUSE);
        check("pause from the notification", until(() -> pause.equals("Resume"), 3000));
        check("no live score while paused", until(() -> !text.contains("\n"), 3000));
        Thread.sleep(1500);
        int before = frames.get();
        Thread.sleep(2000);
        check("nothing is painted while paused: " + (frames.get() - before), frames.get() - before <= 1);
        tap(0.5, 0.5);
        check("a tap opens the card", until(Try::card, 3000));
        Thread.sleep(900);
        picture("card-dark");
        check("the card fits on the screen: " + place[2], place[0] >= 0 && place[2] <= 1080);
        Core.touch(Core.OUTSIDE, 0, 0);
        check("a touch beside it closes the card", until(Try::pill, 3000));
        Core.touch(Core.DOWN, place[2] / 2f, place[3] / 2f);
        Thread.sleep(500);
        Core.touch(Core.LONG, place[2] / 2f, place[3] / 2f);
        check("a long press opens the menu", until(() -> place[3] > 500, 3000));
        Thread.sleep(900);
        picture("menu");
        Core.touch(Core.OUTSIDE, 0, 0);
        check("and it closes again", until(Try::pill, 3000));
        Core.screen(1080, 2200, DENSITY, false, false);
        Thread.sleep(400);
        tap(0.5, 0.5);
        until(Try::card, 3000);
        Thread.sleep(900);
        picture("card-light");
        Core.touch(Core.OUTSIDE, 0, 0);
        Core.screen(1080, 2200, DENSITY, true, false);
        Core.signal(Core.PAUSE);
        boolean moment = until(() -> place[3] > 200 && place[3] < 400, 40000);
        Thread.sleep(1200);
        picture("moment");
        check("moments are played", moment);
        // In the middle of the animation
        Core.signal(Core.SCREEN_OFF);
        Thread.sleep(300);
        int stopped = frames.get();
        Thread.sleep(4000);
        check("nothing happens while the screen is off", frames.get() == stopped);
        Core.signal(Core.SCREEN_ON);
        check("and it goes on afterwards", until(() -> frames.get() > stopped && shown, 6000));
        Core.screen(2200, 1000, DENSITY, true, false);
        check("it turns with the screen", until(() -> Math.abs(place[0] * 2 + place[2] - 2200) <= 1, 3000));
        Core.screen(720, 1400, 2.0f, true, false);
        check("it fits on a small phone", until(() -> place[0] >= 0 && place[2] <= 720, 3000));
        Core.signal(Core.HIDE);
        check("hide", until(() -> !shown && hide.startsWith("Show"), 3000));
        Core.signal(Core.OPENED);
        check("opening the app again shows it", until(() -> shown, 3000));
        Core.signal(Core.END);
        check("it ends", until(() -> ended[1], 5000) && ended[0]);
        check("the settings are saved", Files.size(folder.resolve("cricket-island/island.json")) > 50);
        System.out.println("frames: " + frames.get());
        Runtime.getRuntime().halt(0);
    }
}
