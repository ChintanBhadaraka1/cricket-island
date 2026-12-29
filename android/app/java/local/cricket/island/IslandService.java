package local.cricket.island;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ServiceInfo;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.graphics.PixelFormat;
import android.graphics.Point;
import android.graphics.Rect;
import android.hardware.display.DisplayManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.Process;
import android.provider.Settings;
import android.util.Log;
import android.view.Display;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.WindowMetrics;
import java.nio.ByteBuffer;

/** Keeps the island on the screen: its floating window, its notification, and the thread on which Rust runs it. */
public final class IslandService extends Service implements Core.Phone {
    private static final String TAG = "CricketIsland", CHANNEL = "score";
    private static final int NOTICE = 1;

    private final Handler main = new Handler(Looper.getMainLooper());
    private WindowManager windows;
    private WindowManager.LayoutParams place;
    private IslandView view;
    private Thread island;
    /** Higher than the pill and the moments, lower than the card, the list and the menu */
    private int pillHeight;
    /** The score alone, for the capsule around the camera; empty while no match is followed. */
    private String score = "";
    private String text = "", pause = "", hide = "";

    private final BroadcastReceiver power = new BroadcastReceiver() {
        @Override
        public void onReceive(Context c, Intent i) {
            Core.signal(Intent.ACTION_SCREEN_OFF.equals(i.getAction()) ? Core.SCREEN_OFF : Core.SCREEN_ON);
        }
    };

    @Override
    public IBinder onBind(Intent i) {
        return null;
    }

    @Override
    public int onStartCommand(Intent i, int flags, int id) {
        String action = i == null ? null : i.getAction();
        // Android wants the notification within seconds, whatever happens next.
        if (island == null) {
            channel();
            if (Build.VERSION.SDK_INT >= 34) {
                startForeground(NOTICE, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            } else {
                startForeground(NOTICE, notification());
            }
            if (!Settings.canDrawOverlays(this)) {
                stopSelf();
                return START_NOT_STICKY;
            }
            open(i != null && i.getBooleanExtra("demo", false));
        } else if ("pause".equals(action)) {
            Core.signal(Core.PAUSE);
        } else if ("hide".equals(action)) {
            Core.signal(Core.HIDE);
        } else if ("quit".equals(action)) {
            Core.signal(Core.END);
        } else {
            Core.signal(Core.OPENED);
        }
        return START_STICKY;
    }

    private void open(boolean demo) {
        System.loadLibrary("island");
        Display screen = getSystemService(DisplayManager.class).getDisplay(Display.DEFAULT_DISPLAY);
        Context context = createDisplayContext(screen);
        if (Build.VERSION.SDK_INT >= 30) {
            context = context.createWindowContext(WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY, null);
        }
        windows = context.getSystemService(WindowManager.class);
        place = new WindowManager.LayoutParams(1, 1, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL
                        | WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH
                        | WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED,
                PixelFormat.TRANSLUCENT);
        place.gravity = Gravity.TOP | Gravity.LEFT;
        place.setTitle("Cricket Island");
        view = new IslandView(context);
        view.setVisibility(View.GONE);
        windows.addView(view, place);

        Core.phone = this;
        measure();
        IntentFilter f = new IntentFilter(Intent.ACTION_SCREEN_OFF);
        f.addAction(Intent.ACTION_SCREEN_ON);
        registerReceiver(power, f);
        String folder = getFilesDir().getPath();
        pillHeight = Math.round(130 * getResources().getDisplayMetrics().density);
        island = new Thread(() -> {
            Process.setThreadPriority(Process.THREAD_PRIORITY_DEFAULT + 2); // other apps go first
            if (!Core.run(folder, demo)) Log.e(TAG, "The island could not start");
            main.post(this::stopSelf);
        }, "island");
        island.start();
    }

    /** Tells the island how much room there is between the system's bars. */
    private void measure() {
        int width, height;
        if (Build.VERSION.SDK_INT >= 30) {
            WindowMetrics m = windows.getMaximumWindowMetrics();
            Rect all = m.getBounds();
            Insets bars = m.getWindowInsets().getInsetsIgnoringVisibility(
                    WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            width = all.width() - bars.left - bars.right;
            height = all.height() - bars.top - bars.bottom;
        } else {
            Point size = new Point();
            windows.getDefaultDisplay().getSize(size);
            int bar = getResources().getIdentifier("status_bar_height", "dimen", "android");
            width = size.x;
            height = size.y - (bar == 0 ? 0 : getResources().getDimensionPixelSize(bar));
        }
        Configuration c = getResources().getConfiguration();
        boolean dark = (c.uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
        float speed = Settings.Global.getFloat(getContentResolver(), Settings.Global.ANIMATOR_DURATION_SCALE, 1);
        Core.screen(width, height, getResources().getDisplayMetrics().density, dark, speed == 0);
    }

    @Override
    public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        if (island != null) main.post(this::measure);
    }

    // ---- Called by the island, on its own thread

    @Override
    public void frame(ByteBuffer pixels, int x, int y, int width, int height) {
        view.keep(pixels, x, y, width, height);
        view.large = height > pillHeight;
        if (view.getVisibility() != View.VISIBLE) return;
        main.post(() -> {
            if (view.getParent() == null) return;
            if (place.x != x || place.y != y || place.width != width || place.height != height) {
                place.x = x;
                place.y = y;
                place.width = width;
                place.height = height;
                view.at(x, y);
                windows.updateViewLayout(view, place);
            }
            view.refresh();
        });
        view.waitForScreen();
    }

    @Override
    public void visible(boolean on) {
        main.post(() -> {
            view.setVisibility(on ? View.VISIBLE : View.GONE);
            if (on) view.refresh();
        });
    }

    @Override
    public void notice(String text, String pause, String hide) {
        main.post(() -> {
            int line = text.indexOf('\n');
            this.text = line < 0 ? text : text.substring(0, line);
            score = line < 0 ? "" : text.substring(line + 1);
            this.pause = pause;
            this.hide = hide;
            if (island.isAlive()) getSystemService(NotificationManager.class).notify(NOTICE, notification());
        });
    }

    @Override
    public void open(String url) {
        main.post(() -> {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            } catch (RuntimeException e) {
                Log.w(TAG, "No app opens " + url);
            }
        });
    }

    @Override
    public void failed(String why) {
        Log.e(TAG, why);
    }

    // ---- The notification

    private void channel() {
        if (Build.VERSION.SDK_INT >= 36) {
            Log.i(TAG, "Live Updates allowed: "
                    + getSystemService(NotificationManager.class).canPostPromotedNotifications());
        }
        NotificationChannel c = new NotificationChannel(CHANNEL, getString(R.string.channel),
                NotificationManager.IMPORTANCE_LOW);
        c.setShowBadge(false);
        getSystemService(NotificationManager.class).createNotificationChannel(c);
    }

    private Notification notification() {
        Notification.Builder b = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.notice)
                .setContentTitle(text.isEmpty() ? getString(R.string.app) : text)
                .setContentText(getString(R.string.notice))
                .setContentIntent(tell("open"))
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setCategory(Notification.CATEGORY_SERVICE)
                .setVisibility(Notification.VISIBILITY_PUBLIC);
        if (Build.VERSION.SDK_INT >= 31) {
            b.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE);
        }
        // Android 16 shows a followed match as a "Live Update": a small capsule at the camera, on phones that have it.
        if (Build.VERSION.SDK_INT >= 36 && !score.isEmpty()) {
            Bundle ask = new Bundle();
            ask.putBoolean("android.requestPromotedOngoing", true);
            b.addExtras(ask).setShortCriticalText(score);
        }
        if (!pause.isEmpty()) b.addAction(new Notification.Action.Builder(null, pause, tell("pause")).build());
        if (!hide.isEmpty()) b.addAction(new Notification.Action.Builder(null, hide, tell("hide")).build());
        b.addAction(new Notification.Action.Builder(null, getString(R.string.quit), tell("quit")).build());
        return b.build();
    }

    private PendingIntent tell(String action) {
        return PendingIntent.getService(this, 0, new Intent(this, IslandService.class).setAction(action),
                PendingIntent.FLAG_IMMUTABLE);
    }

    @Override
    public void onDestroy() {
        super.onDestroy();
        if (island == null) return;
        Core.signal(Core.END); // saves the settings
        try {
            island.join(2000);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        unregisterReceiver(power);
        windows.removeView(view);
        // Slint can only be started once in a process, and this one has nothing else to do.
        main.post(() -> Process.killProcess(Process.myPid()));
    }
}
