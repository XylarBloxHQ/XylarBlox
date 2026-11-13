#!/usr/bin/env python3
"""Adapter tests. Network responses and tiny client archives are test fixtures."""
import contextlib
import os
import importlib.util
import io
from pathlib import Path
import plistlib
import stat
import tempfile
import types
import unittest
from unittest.mock import patch
import urllib.request
import zipfile

root = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('mac_bridge', root / 'src/runtime/macoblox_bridge.py')
bridge = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bridge)


def archive(entries):
    out = io.BytesIO()
    with zipfile.ZipFile(out, 'w') as z:
        for name, content in entries:
            z.writestr(name, content)
    return out.getvalue()


def client_archive():
    return archive([
        ('RobloxPlayer.app/Contents/Info.plist', plistlib.dumps({'CFBundleIdentifier': 'com.roblox.RobloxPlayer', 'CFBundleShortVersionString': '0.746.test'})),
        ('RobloxPlayer.app/Contents/MacOS/RobloxPlayer', b'\xcf\xfa\xed\xfe' + b'test-only executable fixture'),
    ])


class Response(io.BytesIO):
    def __init__(self, data, size=None):
        super().__init__(data)
        self.headers = {'Content-Length': str(len(data) if size is None else size)}
        self.url = 'https://setup.rbxcdn.com/mac/version-0123456789abcdef-RobloxPlayer.zip'


class AdapterTests(unittest.TestCase):
    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory(prefix='xylar-bridge-test-')
        self.base = Path(self.scratch.name)

    def tearDown(self):
        self.scratch.cleanup()

    def core(self):
        data = self.base / 'data'
        return types.SimpleNamespace(
            DATA_DIR=data, APP_BUNDLE=data / 'RobloxPlayer.app', BACKUPS=data / 'backups',
            FAST_FLAGS=data / 'RobloxPlayer.app/Contents/MacOS/ClientSettings/ClientAppSettings.json',
            latest_version=lambda: ('0.746.test', 'version-0123456789abcdef'),
            DOWNLOAD_URL='https://setup.rbxcdn.com/mac/{upload}-RobloxPlayer.zip',
            load_fast_flags=lambda: {}, save_fast_flags=lambda _: None,
            installed_version=lambda: '0.746.test',
        )

    def test_installs_validated_client_and_preserves_previous_bundle(self):
        c = self.core()
        c.APP_BUNDLE.mkdir(parents=True)
        (c.APP_BUNDLE / 'previous').write_text('original')
        with patch.object(bridge.urllib.request, 'urlopen', return_value=Response(client_archive())), contextlib.redirect_stdout(io.StringIO()) as events:
            bridge.install(c, self.base / 'stage')
        self.assertTrue((c.APP_BUNDLE / 'Contents/MacOS/RobloxPlayer').stat().st_mode & 0o100)
        self.assertEqual(next(c.BACKUPS.glob('*.app')).joinpath('previous').read_text(), 'original')
        self.assertIn('"received":', events.getvalue())
        self.assertFalse((self.base / 'stage').exists())

    def test_update_keeps_settings_backup_and_one_previous_client(self):
        c = self.core()
        backup = c.FAST_FLAGS.with_name('ClientAppSettings.json.xylar-backup')
        backup.parent.mkdir(parents=True)
        backup.write_text('{"original":true}')
        for n in range(3):
            stale = c.BACKUPS / f'RobloxPlayer-{n}.app'
            stale.mkdir(parents=True)
            os.utime(stale, (n, n))
        with patch.object(bridge.urllib.request, 'urlopen', return_value=Response(client_archive())), contextlib.redirect_stdout(io.StringIO()):
            bridge.install(c, self.base / 'stage')
        self.assertEqual(backup.read_text(), '{"original":true}')
        self.assertEqual(len(list(c.BACKUPS.glob('RobloxPlayer-*.app'))), 1)

    def test_truncated_download_leaves_previous_client_unchanged(self):
        c = self.core()
        c.APP_BUNDLE.mkdir(parents=True)
        (c.APP_BUNDLE / 'previous').write_text('original')
        with patch.object(bridge.urllib.request, 'urlopen', return_value=Response(client_archive(), size=999999)), contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaisesRegex(ValueError, 'Incomplete'):
                bridge.install(c, self.base / 'stage')
        self.assertEqual((c.APP_BUNDLE / 'previous').read_text(), 'original')
        self.assertFalse((self.base / 'stage').exists())

    def test_failed_configuration_restores_previous_client(self):
        c = self.core()
        c.APP_BUNDLE.mkdir(parents=True)
        (c.APP_BUNDLE / 'previous').write_text('original')
        c.load_fast_flags = lambda: {'DFIntTextureQualityOverride': 1}
        c.save_fast_flags = lambda _: (_ for _ in ()).throw(OSError('test-only write failure'))
        with patch.object(bridge.urllib.request, 'urlopen', return_value=Response(client_archive())), contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(OSError):
                bridge.install(c, self.base / 'stage')
        self.assertEqual((c.APP_BUNDLE / 'previous').read_text(), 'original')

    def test_rejects_traversal_and_absolute_archive_paths(self):
        for name in ('../escape', '/absolute', 'RobloxPlayer.app/../../escape', 'RobloxPlayer.app\\escape'):
            with self.subTest(name=name):
                path = self.base / 'bad.zip'
                path.write_bytes(archive([(name, b'bad')]))
                with self.assertRaises(ValueError):
                    bridge.unpack_client(path, self.base / 'unpack')
        self.assertFalse((self.base / 'escape').exists())

    def test_rejects_archive_writes_through_symlinks(self):
        path = self.base / 'bad.zip'
        link = zipfile.ZipInfo('RobloxPlayer.app/link')
        link.create_system = 3
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        with zipfile.ZipFile(path, 'w') as z:
            z.writestr(link, 'other')
            z.writestr('RobloxPlayer.app/link/child', b'bad')
        with self.assertRaisesRegex(ValueError, 'through a symlink'):
            bridge.unpack_client(path, self.base / 'unpack')

    def test_allows_contained_framework_symlinks(self):
        path = self.base / 'good.zip'
        link = zipfile.ZipInfo('RobloxPlayer.app/Current')
        link.create_system = 3
        link.external_attr = (stat.S_IFLNK | 0o777) << 16
        with zipfile.ZipFile(path, 'w') as z:
            z.writestr('RobloxPlayer.app/Versions/A/data', b'test')
            z.writestr(link, 'Versions/A')
        bridge.unpack_client(path, self.base / 'unpack')
        self.assertEqual((self.base / 'unpack/RobloxPlayer.app/Current/data').read_bytes(), b'test')

    def test_rejects_unrelated_bundle_identity(self):
        c = self.core()
        data = archive([('RobloxPlayer.app/Contents/Info.plist', plistlib.dumps({'CFBundleIdentifier': 'test.unrelated'}))])
        with patch.object(bridge.urllib.request, 'urlopen', return_value=Response(data)), contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaisesRegex(ValueError, 'official Roblox'):
                bridge.install(c, self.base / 'stage')
        self.assertFalse(c.APP_BUNDLE.exists())

    def test_diagnoses_egl_failure_without_exposing_log_secrets(self):
        log = self.base / 'engine.log'
        log.write_text('cookie=test-secret\neglCreateWindowSurface failed (EGL error 0x300b)\n')
        error = bridge.game_failure(log, 1)
        self.assertIn('EGL', error)
        self.assertNotIn('test-secret', error)
        self.assertNotIn('test-secret', bridge.safe_error(Exception('cookie=test-secret\nSafe diagnostic')))
        self.assertNotIn('secret', bridge.safe_error(Exception('https://example.test/path?auth=secret')))

    def test_crash_reporter_failure_is_reported_before_benign_egl_warning(self):
        log = self.base / 'engine.log'
        log.write_text('eglCreateWindowSurface failed (EGL error 0x300b)\n'
                       'RBXCRASH: UnhandledException (St13runtime_error Failed to initialize crash reporter)\n')
        self.assertIn('crash reporter', bridge.game_failure(log, 1))

    def launch_core(self, script, results):
        """A fake engine whose sessions exit with `results`, writing each log."""
        core = self.core()
        core.APP_BUNDLE.joinpath('Contents/MacOS').mkdir(parents=True, exist_ok=True)
        core.APP_BUNDLE.joinpath('Contents/MacOS/RobloxPlayer').write_bytes(b'x')
        core.LAUNCH_SCRIPT = script
        core.load_settings = lambda: {}
        runs = []
        base = self.base

        class Session:
            def __init__(self, settings):
                self.log_path = base / f'launch-{len(runs)}.log'

            def shim_variables(self):
                return ['MACOBLOX_AUDIO=0']

            def start(self):
                status, text = results[len(runs)]
                runs.append(self.shim_variables())
                self.log_path.write_text(text)
                self.status = status

            def poll(self):
                return self.status

            def finish(self):
                pass
        core.RobloxSession = Session
        return core, runs

    def test_launch_loads_compat_library_and_reports_measured_steps(self):
        dylib = self.base / 'compat/libXylarCompat.dylib'
        dylib.parent.mkdir()
        dylib.write_bytes(b'\xcf\xfa\xed\xfe')
        core, runs = self.launch_core(bridge.COMPAT_INSERT + '\nexec ./RobloxPlayer\n', [
            (0, '[MacOBlox] libMacOBloxShims loaded.\n[MacOBlox Hook] -[NSApplication run] entered!\n'
                'Running the crashpad handler main function with 28 arguments\n'
                'cookie=test-secret\n')])
        err = io.StringIO()
        with patch.dict(os.environ, DISPLAY=':0'), contextlib.redirect_stderr(err):
            bridge.launch(core, dylib)
        self.assertIn(':$XYLAR_COMPAT_DYLIB"', core.LAUNCH_SCRIPT)
        self.assertIn(f'XYLAR_COMPAT_DYLIB=/Volumes/SystemRoot{dylib}', runs[0])
        self.assertTrue(any(v.startswith('XYLAR_CPU_BRAND=') for v in runs[0]))
        steps = [line for line in err.getvalue().splitlines() if line.startswith('XYLAR_EVENT ')]
        self.assertEqual([int(line.split('"step": ')[1].split(',')[0]) for line in steps], [1, 2, 3, 4, 5])
        self.assertIn('XYLAR_LOG [MacOBlox] libMacOBloxShims loaded.', err.getvalue())
        self.assertNotIn('test-secret', err.getvalue())

    def test_launch_repairs_crash_reporter_failure_automatically(self):
        crash = 'RBXCRASH: UnhandledException (St13runtime_error Failed to initialize crash reporter)\n'
        core, runs = self.launch_core('exec ./RobloxPlayer\n', [(1, crash), (0, '')])
        err = io.StringIO()
        with patch.dict(os.environ, DISPLAY=':0'), contextlib.redirect_stderr(err):
            bridge.launch(core, self.base / 'missing.dylib')
        self.assertEqual(len(runs), 2)
        self.assertIn('"attempt": 2', err.getvalue())
        self.assertIn('compatibility library not loaded', err.getvalue())

    def test_launch_stops_after_failed_repairs_and_other_errors(self):
        crash = 'Failed to initialize crash reporter\n'
        core, runs = self.launch_core('', [(1, crash)] * bridge.ATTEMPTS)
        with patch.dict(os.environ, DISPLAY=':0'), contextlib.redirect_stderr(io.StringIO()):
            with self.assertRaisesRegex(RuntimeError, 'automatic repair'):
                bridge.launch(core, self.base / 'missing.dylib')
        self.assertEqual(len(runs), bridge.ATTEMPTS)
        core, runs = self.launch_core('', [(1, 'Cannot open mnt namespace\n'), (0, '')])
        with patch.dict(os.environ, DISPLAY=':0'), contextlib.redirect_stderr(io.StringIO()):
            with self.assertRaisesRegex(RuntimeError, 'mount namespace'):
                bridge.launch(core, self.base / 'missing.dylib')
        self.assertEqual(len(runs), 1)

    def test_redirects_cannot_downgrade_tls_or_leave_roblox_cdn(self):
        handler = bridge.HttpsRedirect()
        request = urllib.request.Request('https://setup.rbxcdn.com/official.zip')
        for url in ('http://setup.rbxcdn.com/official.zip', 'https://rbxcdn.com.evil.test/payload'):
            with self.assertRaises(ValueError):
                handler.redirect_request(request, None, 302, 'redirect', {}, url)


if __name__ == '__main__':
    unittest.main(verbosity=2)
