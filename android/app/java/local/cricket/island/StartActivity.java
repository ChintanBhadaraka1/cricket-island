package local.cricket.island;

import android.Manifest;
import android.app.Activity;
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
        } else {
            start();
        }
    }

    private void start() {
        startForegroundService(new Intent(this, IslandService.class)
                .putExtra("demo", getIntent().getBooleanExtra("demo", false)));
        finish();
    }

    private void explain() {
        int dp = Math.round(getResources().getDisplayMetrics().density);
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setGravity(Gravity.CENTER);
        page.setPadding(32 * dp, 32 * dp, 32 * dp, 32 * dp);
        TextView title = new TextView(this), text = new TextView(this);
        title.setText(R.string.app);
        title.setTextSize(26);
        title.setGravity(Gravity.CENTER);
        text.setText(R.string.explain);
        text.setTextSize(16);
        text.setPadding(0, 16 * dp, 0, 24 * dp);
        Button allow = new Button(this);
        allow.setText(R.string.allow);
        allow.setOnClickListener(v -> openSettings(Settings.ACTION_MANAGE_OVERLAY_PERMISSION));
        TextView help = new TextView(this);
        help.setText(R.string.blocked);
        help.setTextSize(14);
        help.setPadding(0, 32 * dp, 0, 8 * dp);
        Button details = new Button(this);
        details.setText(R.string.details);
        details.setOnClickListener(v -> openSettings(Settings.ACTION_APPLICATION_DETAILS_SETTINGS));
        page.addView(title);
        page.addView(text);
        page.addView(allow);
        page.addView(help);
        page.addView(details);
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
