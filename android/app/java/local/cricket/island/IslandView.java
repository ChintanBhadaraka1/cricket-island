package local.cricket.island;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.os.Build;
import android.os.SystemClock;
import android.view.Choreographer;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import java.nio.ByteBuffer;
import java.util.concurrent.Semaphore;
import java.util.concurrent.TimeUnit;

/** Shows the frames that Rust painted, and passes touches on. */
final class IslandView extends View {
    private final int slop;
    private float startX, startY;
    private boolean held;
    private final Runnable longPress = () -> {
        held = true;
        Core.touch(Core.LONG, startX, startY);
    };

    /** Two pictures in turn: one is shown while the other one is filled. Guarded by `this`. */
    private Bitmap shown, spare;
    private int frameX, frameY;
    private int windowX, windowY;

    /** For this long after a touch in another app, the island paints less often, so that app has the phone to itself. */
    private static final long BUSY = 1500;
    private volatile long touchedElsewhere = -BUSY;
    /** The pill needs no touches from elsewhere. Only a larger view has to know when to close. */
    volatile boolean large;
    /** The last touch on the island itself. The card may still be on its way when the next touch comes. */
    private long touchedHere = -BUSY;
    private final Semaphore turn = new Semaphore(0);
    private final Choreographer.FrameCallback screenIsReady = t -> turn.release();

    IslandView(Context c) {
        super(c);
        slop = ViewConfiguration.get(c).getScaledTouchSlop();
        setContentDescription(c.getString(R.string.app));
        // The app below decides how fast the screen refreshes, never the island.
        if (Build.VERSION.SDK_INT >= 35) setRequestedFrameRate(REQUESTED_FRAME_RATE_CATEGORY_NO_PREFERENCE);
    }

    /** Called on the island's thread. */
    synchronized void keep(ByteBuffer pixels, int x, int y, int width, int height) {
        Bitmap b = spare;
        if (b == null || b.getWidth() != width || b.getHeight() != height) {
            b = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
        }
        b.copyPixelsFromBuffer(pixels);
        spare = shown;
        shown = b;
        frameX = x;
        frameY = y;
    }

    /** Called on the main thread: shows the newest frame with the screen's next refresh. */
    void refresh() {
        postInvalidateOnAnimation();
        Choreographer.getInstance().postFrameCallback(screenIsReady);
    }

    /** Called on the island's thread after every frame: waits until the screen has taken it, so frames never pile up. */
    void waitForScreen() {
        try {
            turn.tryAcquire(100, TimeUnit.MILLISECONDS);
            turn.drainPermits();
            if (!large && SystemClock.uptimeMillis() - touchedElsewhere < BUSY) Thread.sleep(25);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    void at(int x, int y) {
        windowX = x;
        windowY = y;
    }

    @Override
    protected synchronized void onDraw(Canvas c) {
        // A frame can be newer than the window's size. Drawn from the screen's corner, the island still stays in place.
        if (shown != null) c.drawBitmap(shown, frameX - windowX, frameY - windowY, null);
    }

    @Override
    @SuppressWarnings("ClickableViewAccessibility")
    public boolean onTouchEvent(MotionEvent e) {
        float x = e.getX(), y = e.getY();
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_OUTSIDE:
                touchedElsewhere = SystemClock.uptimeMillis();
                if (large || touchedElsewhere - touchedHere < BUSY) Core.touch(Core.OUTSIDE, 0, 0);
                break;
            case MotionEvent.ACTION_DOWN:
                held = false;
                touchedHere = SystemClock.uptimeMillis();
                startX = x;
                startY = y;
                postDelayed(longPress, ViewConfiguration.getLongPressTimeout());
                Core.touch(Core.DOWN, x, y);
                break;
            case MotionEvent.ACTION_MOVE:
                if (Math.hypot(x - startX, y - startY) > slop) removeCallbacks(longPress);
                if (!held) Core.touch(Core.MOVE, x, y);
                break;
            case MotionEvent.ACTION_UP:
                removeCallbacks(longPress);
                if (!held) Core.touch(Core.UP, x, y);
                break;
            case MotionEvent.ACTION_CANCEL:
                removeCallbacks(longPress);
                if (!held) Core.touch(Core.UP, -99, -99);
                break;
            default:
        }
        return true;
    }
}
