package local.cricket.island;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import java.nio.ByteBuffer;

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

    IslandView(Context c) {
        super(c);
        slop = ViewConfiguration.get(c).getScaledTouchSlop();
        setContentDescription(c.getString(R.string.app));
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
                Core.touch(Core.OUTSIDE, 0, 0);
                break;
            case MotionEvent.ACTION_DOWN:
                held = false;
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
