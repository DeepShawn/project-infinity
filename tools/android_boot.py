"""Prepare the newly booted Android emulator. Never repeat an install or game input."""
import json
from pathlib import Path
import subprocess
import sys
import time


def prepare(adb, expected, folder):
    start = time.monotonic()
    # This replaces the old 180 x two second poll. A hung adb counts against it.
    deadline = start + 360
    with (folder / 'boot.jsonl').open('w', encoding='utf-8') as log:
        def shell(command, *, ready=False):
            for attempt in range(1, 181 if ready else 4):
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    break
                try:
                    result = subprocess.run(
                        [adb, 'shell', *command.split()], capture_output=True, text=True,
                        timeout=min(12, remaining), errors='replace', check=False)
                    code, output, detail = result.returncode, result.stdout.strip(), result.stderr.strip()
                except subprocess.TimeoutExpired:
                    code, output, detail = 'timeout', '', 'adb did not return'
                event = dict(ms=round(1000 * (time.monotonic() - start)), command=command,
                             attempt=attempt, status=code, output=output[:240], error=detail[:240])
                print(json.dumps(event, ensure_ascii=False), file=log, flush=True)
                if code == 0 and (not ready or output == '1'):
                    return output
                # Allow transient shell transport failures only on these idempotent
                # pre-install setup operations. Keep every failure in the artifact.
                if code not in (0, 255, 'timeout') or (not ready and attempt == 3):
                    raise RuntimeError(f'Android setup failed: {event}')
                time.sleep(max(0, min(2, deadline - time.monotonic())))
            raise TimeoutError(f'Android setup deadline: {command}')

        shell('getprop sys.boot_completed', ready=True)
        actual = shell('getprop ro.build.version.sdk')
        if actual != expected or not actual.isdecimal():
            raise ValueError(f'Expected API {expected}, found {actual!r}')
        (folder / 'sdk.txt').write_text(actual + '\n', encoding='ascii')
        shell('settings put global window_animation_scale 0')
        shell('settings put secure immersive_mode_confirmations confirmed')
        shell('svc power stayon true')
        if actual == '26':
            # WindowManager rotation commands do not exist on Android 8.
            shell('settings put system accelerometer_rotation 0')
            shell('settings put system user_rotation 0')
        else:
            shell('wm user-rotation lock 0')


if __name__ == '__main__':
    prepare(sys.argv[1], sys.argv[2], Path(sys.argv[3]))
