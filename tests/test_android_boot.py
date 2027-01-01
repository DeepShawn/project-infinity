"""Android cold-start protocol. Actual APKs and emulator run in native.yml."""
import json
from pathlib import Path
from subprocess import CompletedProcess, TimeoutExpired
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch

from tools.android_boot import prepare


def reply(text='', status=0):
    return CompletedProcess([], status, text, 'offline' if status == 255 else '')


class AndroidBoot(TestCase):
    def setUp(self):
        d = TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.folder = Path(d.name)
        self.clock = 0
        for name in ('subprocess.run', 'time.sleep', 'time.monotonic'):
            mock = patch('tools.android_boot.' + name)
            self.addCleanup(mock.stop)
            setattr(self, name.split('.')[-1] + '_stub', mock.start())
        self.monotonic_stub.side_effect = lambda: self.clock
        self.sleep_stub.side_effect = lambda seconds: setattr(self, 'clock', self.clock + seconds)

    def events(self):
        return [json.loads(s) for s in (self.folder / 'boot.jsonl').read_text().splitlines()]

    def test_partial_boot_and_unavailable_settings_service_are_recorded(self):
        self.run_stub.side_effect = [
            reply(''), reply('0'), reply('1\r\n'), reply('26\r\n'), reply(status=255),
            reply(), reply(), reply(), reply(), reply()]
        prepare('/adb', '26', self.folder)
        self.assertEqual((self.folder / 'sdk.txt').read_text(), '26\n')
        events = self.events()
        self.assertEqual(len(events), 10)
        self.assertEqual([e['attempt'] for e in events], [1, 2, 3, 1, 1, 2, 1, 1, 1, 1])
        self.assertEqual(events[4]['status'], 255)
        self.assertEqual(events[4]['error'], 'offline')
        self.assertEqual(events[4]['command'], events[5]['command'])
        self.assertEqual(events[-1]['command'], 'settings put system user_rotation 0')
        self.assertEqual(events[-1]['ms'], 6000)
        for call, event in zip(self.run_stub.call_args_list, events):
            self.assertEqual(call.args[0], ['/adb', 'shell', *event['command'].split()])

    def test_api_34_locks_rotation_after_a_bounded_transport_timeout(self):
        self.run_stub.side_effect = [TimeoutExpired('adb', 12), reply('1'), reply('34')] + [reply()] * 4
        prepare('adb', '34', self.folder)
        self.assertEqual(self.events()[0]['status'], 'timeout')
        self.assertEqual(self.events()[-1]['command'], 'wm user-rotation lock 0')

    def test_wrong_sdk_stops_before_any_setting(self):
        self.run_stub.side_effect = [reply('1'), reply('34')]
        with self.assertRaisesRegex(ValueError, 'Expected API 26'):
            prepare('adb', '26', self.folder)
        self.assertFalse((self.folder / 'sdk.txt').exists())
        self.assertEqual(len(self.events()), 2)

    def test_non_transient_command_error_is_final(self):
        self.run_stub.side_effect = [reply('1'), reply('34'), reply(status=1)]
        with self.assertRaisesRegex(RuntimeError, 'window_animation_scale'):
            prepare('adb', '34', self.folder)
        self.assertEqual(len(self.events()), 3)

    def test_permanent_transport_error_exhausts_three_attempts(self):
        self.run_stub.side_effect = [reply('1'), reply('26')] + [reply(status=255)] * 3
        with self.assertRaisesRegex(RuntimeError, '255'):
            prepare('adb', '26', self.folder)
        self.assertEqual(len(self.events()), 5)
        self.assertEqual(self.events()[-1]['attempt'], 3)

    def test_never_configure_android_after_boot_budget(self):
        def stalled(*args, timeout, **kwargs):
            self.assertGreater(timeout, 0)
            self.assertLessEqual(timeout, 12)
            self.clock += timeout
            raise TimeoutExpired('adb', timeout)
        self.run_stub.side_effect = stalled
        with self.assertRaisesRegex(TimeoutError, 'sys.boot_completed'):
            prepare('adb', '26', self.folder)
        self.assertEqual(self.clock, 360)
        self.assertEqual({e['command'] for e in self.events()}, {'getprop sys.boot_completed'})
