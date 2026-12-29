package io.github.deepshawn.infinity;

import android.app.AlertDialog;
import android.app.NativeActivity;
import android.content.ActivityNotFoundException;
import android.content.BroadcastReceiver;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.PowerManager;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.provider.MediaStore;
import android.system.ErrnoException;
import android.system.Os;
import android.text.InputType;
import android.view.DisplayCutout;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.Toast;
import java.util.concurrent.atomic.AtomicBoolean;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * The game is a native library. This class only does what Android lets nobody but Java do: dialogs,
 * sharing, vibration, files that the player chooses, and sensors.
 */
public final class Game extends NativeActivity implements SensorEventListener {
    static { System.loadLibrary("infinity"); }
    private static final int EXPORT = 1, IMPORT = 2;
    private static final AtomicBoolean reading = new AtomicBoolean();
    private static native int receive(long visit, InputStream source) throws IOException;

    /** Tells the game something; see `said` in platforms/native/src/os/mod.rs. */
    private static native void said(String what, String text);
    /** What a sensor feels: 0 the pull of gravity in g, 1 the turning in radians per second. */
    private static native void felt(int kind, float x, float y, float z, int quarters);

    private boolean feels, here;
    private long pickerVisit;
    private byte[] leaving;

    @Override protected void onCreate(Bundle state) {
        // Only log visible test targets on request in a debuggable package.
        if ((getApplicationInfo().flags & android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE) != 0
                && getIntent().getBooleanExtra("survey", false)) {
            try {
                Os.setenv("INFINITY_SURVEY", "1", true);
                if (getIntent().getBooleanExtra("paper", false)) {
                    Os.setenv("INFINITY_GPU", "paper", true);
                }
            }
            catch (ErrnoException e) { throw new IllegalStateException(e); }
        }
        if (Build.VERSION.SDK_INT >= 28) {
            WindowManager.LayoutParams a = getWindow().getAttributes();
            a.layoutInDisplayCutoutMode = Build.VERSION.SDK_INT >= 30 ? WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS : WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            getWindow().setAttributes(a);
        }
        super.onCreate(state);
        getWindow().getDecorView().setOnApplyWindowInsetsListener((v, i) -> { covered(i); return v.onApplyWindowInsets(i); });
        full();
        if (state == null) opened(getIntent());
    }
    @Override protected void onNewIntent(Intent i) { super.onNewIntent(i); opened(i); }
    @Override public void onWindowFocusChanged(boolean has) { super.onWindowFocusChanged(has); if (has) full(); }
    @Override protected void onResume() { super.onResume(); here = true; listen(); power(true); }
    @Override protected void onPause() { here = false; power(false); listen(); super.onPause(); }

    // Publish an operating limit, not an estimated temperature. Keep the API
    // 29 listener in a separate class so Android 8/9 never has to load it.
    private static final class Thermal {
        private Thermal() {}
        static Runnable listen(PowerManager manager) {
            if (Build.VERSION.SDK_INT < 29) return null;
            PowerManager.OnThermalStatusChangedListener listener = status -> limits(manager, status);
            manager.addThermalStatusListener(listener);
            return () -> manager.removeThermalStatusListener(listener);
        }
    }
    private Runnable stopThermal;
    private final BroadcastReceiver saver = new BroadcastReceiver() {
        @Override public void onReceive(Context c, Intent i) {
            PowerManager m = getSystemService(PowerManager.class);
            if (m != null) limits(m, Build.VERSION.SDK_INT >= 29 ? m.getCurrentThermalStatus() : 0);
        }
    };
    private static void limits(PowerManager m, int status) {
        int k = status >= PowerManager.THERMAL_STATUS_CRITICAL ? 3
                : status >= PowerManager.THERMAL_STATUS_SEVERE ? 2
                : status >= PowerManager.THERMAL_STATUS_MODERATE || m.isPowerSaveMode() ? 1 : 0;
        said("power", Integer.toString(k));
    }
    private void power(boolean active) {
        PowerManager m = getSystemService(PowerManager.class);
        if (m == null) return;
        if (active) {
            IntentFilter f = new IntentFilter(PowerManager.ACTION_POWER_SAVE_MODE_CHANGED);
            if (Build.VERSION.SDK_INT >= 33) registerReceiver(saver, f, Context.RECEIVER_NOT_EXPORTED);
            else registerReceiver(saver, f);
            limits(m, Build.VERSION.SDK_INT >= 29 ? m.getCurrentThermalStatus() : 0);
            if (Build.VERSION.SDK_INT >= 29) stopThermal = Thermal.listen(m);
        } else {
            unregisterReceiver(saver);
            if (stopThermal != null) {
                stopThermal.run();
                stopThermal = null;
            }
        }
    }
    @Override @SuppressWarnings("deprecation") public void onTrimMemory(int level) {
        super.onTrimMemory(level);
        // UI_HIDDEN alone just means we went to the background.
        if (level >= TRIM_MEMORY_RUNNING_LOW && level != TRIM_MEMORY_UI_HIDDEN) said("memory", null);
    }

    /** A world that someone has sent, as an address or as text with an address in it. */
    private void opened(Intent i) {
        if (i == null) return;
        String t = Intent.ACTION_SEND.equals(i.getAction()) ? i.getStringExtra(Intent.EXTRA_TEXT) : i.getDataString();
        if (t != null && !t.isEmpty()) said("open", t);
    }
    /** The whole screen belongs to the universe. */
    @SuppressWarnings("deprecation")
    private void full() {
        View v = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            WindowInsetsController c = v.getWindowInsetsController();
            if (c == null) return;
            c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            c.hide(WindowInsets.Type.systemBars());
        } else v.setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
    }
    private void covered(WindowInsets i) {
        if (Build.VERSION.SDK_INT < 28) return;
        DisplayCutout c = i.getDisplayCutout();
        float k = getResources().getDisplayMetrics().density;
        said("safe", c == null ? "0,0,0,0" : c.getSafeInsetLeft() / k + "," + c.getSafeInsetTop() / k + "," + c.getSafeInsetRight() / k + "," + c.getSafeInsetBottom() / k);
    }

    /** Called by the game, from its own thread. */
    @SuppressWarnings("unused")
    private void call(String what, String a, String b, byte[] data) {
        runOnUiThread(() -> {
            try {
                switch (what) {
                    case "buzz": buzz(Long.parseLong(a)); break;
                    case "copy": getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText(getString(R.string.name), a)); break;
                    case "share": startActivity(Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TITLE, a).putExtra(Intent.EXTRA_SUBJECT, a).putExtra(Intent.EXTRA_TEXT, b), null)); break;
                    case "ask": ask(a, b, false); break;
                    case "ask long": ask(a, b, true); break;
                    case "motion": feels = true; listen(); break;
                    case "end_motion": feels = false; listen(); break;
                    case "photo": photo(a, data); break;
                    case "export": leaving = data; startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE, a), EXPORT); break;
                    case "import":
                        if (reading.get() || pickerVisit != 0) tell(R.string.reading);
                        else {
                            long visit = Long.parseLong(a);
                            startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), IMPORT);
                            pickerVisit = visit;
                        }
                        break;
                    default: break;
                }
            } catch (ActivityNotFoundException | IOException | SecurityException e) { tell(R.string.failed); }
        });
    }
    private void tell(int text) { Toast.makeText(this, text, Toast.LENGTH_SHORT).show(); }
    private void buzz(long ms) {
        Vibrator v = getSystemService(Vibrator.class);
        if (v != null && v.hasVibrator()) v.vibrate(VibrationEffect.createOneShot(Math.max(1, Math.min(ms, 400)), VibrationEffect.DEFAULT_AMPLITUDE));
    }
    private void ask(String title, String text, boolean many) {
        EditText e = new EditText(this);
        e.setInputType(many ? InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS : InputType.TYPE_CLASS_TEXT);
        if (many) { e.setMinLines(6); e.setMaxLines(14); e.setGravity(Gravity.TOP | Gravity.START); }
        e.setText(text);
        e.setSelection(e.length());
        int m = Math.round(20 * getResources().getDisplayMetrics().density);
        FrameLayout f = new FrameLayout(this);
        f.setPadding(m, m / 2, m, 0);
        f.addView(e);
        AlertDialog d = new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert).setTitle(title).setView(f)
            .setPositiveButton(R.string.yes, (x, w) -> said("text", e.getText().toString()))
            .setNegativeButton(R.string.no, (x, w) -> said("text", null))
            .setOnCancelListener(x -> said("text", null)).create();
        d.setOnShowListener(x -> e.requestFocus());
        if (d.getWindow() != null) d.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE | WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        d.show();
    }
    private void photo(String name, byte[] data) throws IOException {
        if (Build.VERSION.SDK_INT >= 29) {
            ContentValues v = new ContentValues();
            v.put(MediaStore.Images.Media.DISPLAY_NAME, name);
            v.put(MediaStore.Images.Media.MIME_TYPE, "image/png");
            v.put(MediaStore.Images.Media.RELATIVE_PATH, Environment.DIRECTORY_PICTURES + "/" + getString(R.string.name));
            Uri u = getContentResolver().insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, v);
            if (u == null) throw new IOException("no place for pictures");
            try (OutputStream o = getContentResolver().openOutputStream(u)) { if (o == null) throw new IOException("no stream"); o.write(data); }
        } else try (FileOutputStream o = new FileOutputStream(new File(getExternalFilesDir(Environment.DIRECTORY_PICTURES), name))) { o.write(data); }
        tell(R.string.kept);
    }
    @Override protected void onActivityResult(int asked, int result, Intent i) {
        super.onActivityResult(asked, result, i);
        byte[] out = leaving;
        if (asked == EXPORT) leaving = null;
        long visit = pickerVisit;
        if (asked == IMPORT) pickerVisit = 0;
        Uri u = i == null ? null : i.getData();
        if (result != RESULT_OK || u == null) return;
        try {
            if (asked == EXPORT && out != null) { try (OutputStream o = getContentResolver().openOutputStream(u, "wt")) { if (o == null) throw new IOException("no stream"); o.write(out); } tell(R.string.written); }
            else if (asked == IMPORT && visit != 0) read(u, visit);
        } catch (IOException | SecurityException e) { tell(R.string.failed); }
    }
    private void read(Uri u, long visit) {
        if (!reading.compareAndSet(false, true)) { tell(R.string.reading); return; }
        // The decoder only needs the stream. Do not make a second provider
        // request for a name or retain it with the game state.
        new Thread(() -> {
            boolean ok = false;
            try (InputStream source = getContentResolver().openInputStream(u)) {
                if (source != null) ok = receive(visit, source) != 0;
            } catch (IOException | RuntimeException e) {
                // No prefix is delivered if the stream failed before EOF.
            } finally {
                reading.set(false);
                if (!ok) runOnUiThread(() -> {
                    if (!isFinishing() && !isDestroyed()) tell(R.string.failed);
                });
            }
        }, "world-document").start();
    }

    /** Sensors cost power, so they rest while the game does. */
    private void listen() {
        SensorManager m = getSystemService(SensorManager.class);
        if (m == null) return;
        m.unregisterListener(this);
        if (!feels || !here) return;
        Sensor g = m.getDefaultSensor(Sensor.TYPE_GRAVITY), w = m.getDefaultSensor(Sensor.TYPE_GYROSCOPE);
        if (g == null) g = m.getDefaultSensor(Sensor.TYPE_ACCELEROMETER);
        if (g != null) m.registerListener(this, g, SensorManager.SENSOR_DELAY_GAME);
        if (w != null) m.registerListener(this, w, SensorManager.SENSOR_DELAY_GAME);
    }
    @SuppressWarnings("deprecation")
    private int quarters() { return Build.VERSION.SDK_INT >= 30 && getDisplay() != null ? getDisplay().getRotation() : getWindowManager().getDefaultDisplay().getRotation(); }
    @Override public void onSensorChanged(SensorEvent e) {
        float[] v = e.values;
        // Android reports what it feels like to resist gravity; the game wants the pull itself.
        float k = -1 / SensorManager.GRAVITY_EARTH;
        if (e.sensor.getType() == Sensor.TYPE_GYROSCOPE) felt(1, v[0], v[1], v[2], quarters()); else felt(0, v[0] * k, v[1] * k, v[2] * k, quarters());
    }
    @Override public void onAccuracyChanged(Sensor s, int a) {}
}
