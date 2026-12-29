package local.cricket.island;

import android.Manifest;
import android.app.Activity;
import android.app.NotificationManager;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.view.Gravity;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Asks for what the island needs, starts it, and goes away. */
public final class StartActivity extends Activity {
    private boolean asked;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        asked = saved != null && saved.getBoolean("asked");
    }

    @Override
    protected void onSaveInstanceState(Bundle to) {
        super.onSaveInstanceState(to);
        to.putBoolean("asked", asked);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (!Settings.canDrawOverlays(this)) {
            explain();
        } else if (Build.VERSION.SDK_INT >= 33 && !asked
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            asked = true;
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
        } else if (capsuleOff() && !getPreferences(MODE_PRIVATE).getBoolean("capsule", false)
                && !getIntent().getBooleanExtra("demo", false)) {
            offerCapsule();
        } else {
            start();
        }
    }

    private void start() {
        startForegroundService(new Intent(this, IslandService.class)
                .putExtra("demo", getIntent().getBooleanExtra("demo", false)));
        finish();
    }

    private boolean capsuleOff() {
        return Build.VERSION.SDK_INT >= 36
                && !getSystemService(NotificationManager.class).canPostPromotedNotifications();
    }

    private void explain() {
        page(R.string.explain, R.string.allow, () -> openSettings(Settings.ACTION_MANAGE_OVERLAY_PERMISSION),
                R.string.blocked, R.string.details,
                () -> openSettings(Settings.ACTION_APPLICATION_DETAILS_SETTINGS));
    }

    /** Android 16 can show the score in the capsule at the camera, but it can be off for a new app. Asked only once. */
    private void offerCapsule() {
        getPreferences(MODE_PRIVATE).edit().putBoolean("capsule", true).apply();
        page(R.string.capsule, R.string.turn_on, () -> {
            try {
                startActivity(new Intent(Settings.ACTION_APP_NOTIFICATION_PROMOTION_SETTINGS)
                        .putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName()));
            } catch (RuntimeException e) {
                startActivity(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                        .putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName()));
            }
        }, R.string.capsule_help, R.string.go_on, this::start);
    }

    private void page(int about, int first, Runnable onFirst, int more, int second, Runnable onSecond) {
        int dp = Math.round(getResources().getDisplayMetrics().density);
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setGravity(Gravity.CENTER);
        page.setPadding(32 * dp, 32 * dp, 32 * dp, 32 * dp);
        TextView title = new TextView(this), text = new TextView(this), help = new TextView(this);
        title.setText(R.string.app);
        title.setTextSize(26);
        title.setGravity(Gravity.CENTER);
        text.setText(about);
        text.setTextSize(16);
        text.setPadding(0, 16 * dp, 0, 24 * dp);
        Button one = new Button(this), two = new Button(this);
        one.setText(first);
        one.setOnClickListener(v -> onFirst.run());
        help.setText(more);
        help.setTextSize(14);
        help.setPadding(0, 32 * dp, 0, 8 * dp);
        two.setText(second);
        two.setOnClickListener(v -> onSecond.run());
        for (android.view.View v : new android.view.View[] {title, text, one, help, two}) page.addView(v);
        setContentView(page);
    }

    private void openSettings(String which) {
        try {
            startActivity(new Intent(which, Uri.parse("package:" + getPackageName())));
        } catch (RuntimeException e) {
            startActivity(new Intent(Settings.ACTION_SETTINGS)); // some phones lack the direct page
        }
    }
}
