import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

/** Reproduce the old Game.read capacity with a known stream. No Android SDK. */
public final class IntakeCapacity extends ByteArrayOutputStream {
    private static final int BLOCK = 1 << 16, MOST = 64 << 20;

    private static void measure(int size, int expected, boolean over) throws IOException {
        IntakeCapacity old = new IntakeCapacity();
        InputStream input = new InputStream() {
            int n = size;

            @Override public int read() { throw new AssertionError(); }

            @Override public int read(byte[] b, int off, int len) {
                if (n == 0) return -1;
                int count = Math.min(len, n);
                n -= count;
                return count;
            }
        };
        byte[] b = new byte[BLOCK];
        boolean rejected = false;
        for (int n; (n = input.read(b)) > 0; ) {
            old.write(b, 0, n);
            if (old.size() > MOST) { rejected = true; break; }
        }
        byte[] copy = rejected ? null : old.toByteArray();
        if (rejected != over || old.buf.length != expected ||
                (over ? old.size() != MOST + 1 : copy.length != size))
            throw new AssertionError("unexpected allocation");
        System.out.printf("Input %d, capacity %d, copy %d, rejected %s%n",
                size, old.buf.length, copy == null ? 0 : copy.length, rejected);
    }

    public static void main(String[] args) throws IOException {
        measure((24 << 20) + 1, 32 << 20, false);
        measure(64 << 20, 64 << 20, false);
        measure((64 << 20) + 1, 128 << 20, true);
    }
}
