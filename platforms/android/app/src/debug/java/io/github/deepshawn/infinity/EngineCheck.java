package io.github.deepshawn.infinity;

import android.app.Activity;
import android.app.Instrumentation;
import android.os.Bundle;
import java.io.File;
import java.io.ByteArrayInputStream;
import java.io.InputStream;

/** Offline engine tests on Android, executed before launching the game window. */
public final class EngineCheck extends Instrumentation {
    private static native int check(String folder);
    private static native long ramp(InputStream stream);

    static boolean checkDocuments() {
        byte[] sample = new byte[3 * 65536 + 41];
        for (int i = 0; i < sample.length; i++) sample[i] = (byte)i;
        InputStream shortChunks = new ByteArrayInputStream(sample) {
            @Override public synchronized int read(byte[] dst, int off, int n) {
                return super.read(dst, off, Math.min(n, 7919));
            }
        };
        if (ramp(shortChunks) != sample.length) return false;
        sample[65537] ^= 1;
        return ramp(new ByteArrayInputStream(sample)) == -2;
    }

    @Override public void onCreate(Bundle arguments) {
        super.onCreate(arguments);
        start();
    }

    @Override public void onStart() {
        System.loadLibrary("infinity");
        File root = new File(getTargetContext().getFilesDir(), "selftest");
        boolean ok = checkDocuments() && check(root.getAbsolutePath()) == 1;
        Bundle results = new Bundle();
        results.putString(REPORT_KEY_STREAMRESULT, ok ? "SELFTEST PASSED" : "SELFTEST FAILED");
        finish(ok ? Activity.RESULT_OK : Activity.RESULT_CANCELED, results);
    }
}
