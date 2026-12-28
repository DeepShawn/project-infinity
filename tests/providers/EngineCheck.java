package io.github.deepshawn.infinity;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;

// Same JNI signature as the activity. No Android framework or UI here.
final class Game {
    static native int receive(long visit, InputStream source) throws IOException;
}

/** Run with -Xcheck:jni and a 16 MiB Java heap. The complete copy belongs
 * to Rust. The provider never creates a Java array the size of the file. */
public final class EngineCheck {
    private static native long ramp(InputStream input) throws IOException;
    private static native long control(long query);
    private static final int LIMIT = 64 << 20;
    private static final int BLOCK = 64 << 10;

    private static void check(boolean value) {
        if (!value) throw new AssertionError("document intake");
    }

    private static class Provider extends InputStream {
        private final int length, cap;
        int count;
        byte[] first;

        Provider(int length, int cap) {
            this.length = length;
            this.cap = cap;
        }

        @Override public int read() {
            throw new AssertionError("unexpected scalar read");
        }

        @Override public int read(byte[] buf, int offset, int len) throws IOException {
            if (first == null) first = buf;
            check(first == buf && buf.length == BLOCK && len <= BLOCK && len > 0);
            if (count == length) return -1;
            int n = Math.min(length - count, Math.min(len, cap));
            for (int i = 0; i < n; i++) buf[offset + i] = (byte)(count + i);
            count += n;
            return n;
        }
    }

    public static void main(String[] args) throws Exception {
        System.load(args[0]);
        check(Runtime.getRuntime().maxMemory() <= 16L << 20);
        System.out.println("Java heap limit " + Runtime.getRuntime().maxMemory());
        for (int n : new int[]{0, 1, 127, 129, 65535, 65536, 65537, 193719, LIMIT, LIMIT+1, LIMIT*2}) {
            Provider p = new Provider(n, n <= 200000 ? 607 : BLOCK);
            check(ramp(p) == (n > LIMIT ? -1 : n));
            check(p.count == Math.min(n, LIMIT + 1));
            System.out.println("Input " + n + ", consumed " + p.count + ", reused " + p.first.length);
        }
        check(ramp(new ByteArrayInputStream(new byte[]{0, 1, 3, 3})) == -2);
        check(ramp(new Provider(25, 0)) == -1);
        check(ramp(new Provider(0, 0) {
            @Override public int read(byte[] buf, int off, int len) { return len + 1; }
        }) == -1);

        try {
            int result = Game.receive(control(0), new Provider(120000, 117) {
                @Override public int read(byte[] buf, int off, int len) throws IOException {
                    if (count >= 8192) throw new IOException("provider interrupted");
                    return super.read(buf, off, len);
                }
            });
            check(result == 0);
        } catch (IOException expected) {
            check("provider interrupted".equals(expected.getMessage()));
        }
        check(control(2) == 0 && control(3) == -1);
        int n = 24 * 1024 * 1024 + 1;
        check(Game.receive(control(0), new Provider(n, BLOCK)) == 1);
        check(control(2) == 1 && control(4) == n);
        long stale = control(0);
        control(1);
        Provider early = new Provider(512, 10);
        check(Game.receive(stale, early) == 2 && early.count == 0);
        Provider late = new Provider(1 << 24, BLOCK) {
            @Override public int read(byte[] buf, int off, int len) throws IOException {
                check(control(3) == count);
                int got = super.read(buf, off, len);
                if (count == 2 * BLOCK) control(1);
                return got;
            }
        };
        check(Game.receive(control(0), late) == 2 && late.count == 131072);
        check(control(3) == -1 && control(2) == 1 && control(4) == -1);
        check(Game.receive(control(0), new Provider(100003, 69)) == 1);
        check(control(4) == 100003);
        check(Game.receive(control(0), new Provider(LIMIT + 1, BLOCK)) == 0);
        check(control(2) == 2 && control(3) == -1 && control(4) == -1);
        System.out.println("JNI cancelled at 0 and 131072 bytes, delivered exactly two intact files");
    }
}
