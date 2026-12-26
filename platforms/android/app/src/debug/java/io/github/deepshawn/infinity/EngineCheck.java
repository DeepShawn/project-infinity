package io.github.deepshawn.infinity;

import android.app.Activity;
import android.app.Instrumentation;
import android.os.Bundle;
import java.io.File;

/** Offline engine tests on Android, executed before launching the game window. */
public final class EngineCheck extends Instrumentation {
    private static native int check(String folder);

    @Override public void onCreate(Bundle arguments) {
        super.onCreate(arguments);
        start();
    }

    @Override public void onStart() {
        System.loadLibrary("infinity");
        File root = new File(getTargetContext().getFilesDir(), "selftest");
        boolean ok = check(root.getAbsolutePath()) == 1;
        Bundle results = new Bundle();
        results.putString(REPORT_KEY_STREAMRESULT, ok ? "SELFTEST PASSED" : "SELFTEST FAILED");
        finish(ok ? Activity.RESULT_OK : Activity.RESULT_CANCELED, results);
    }
}
