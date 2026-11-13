"""Small headless adapter for the packaged MIT MacOBlox core API.

Rust owns deployment and process supervision. The bundled Python interpreter
calls the engine without loading its GTK launcher. No passwords are requested.
"""
import json
import os
from pathlib import Path, PurePosixPath
import plistlib
import re
import shutil
import stat
import sys
import time
import urllib.parse
import urllib.request
import zipfile

LIMIT = 2 * 1024 ** 3


class HttpsRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        target = urllib.parse.urlparse(newurl)
        host = target.hostname or ''
        if target.scheme != 'https' or not (host == 'clientsettingscdn.roblox.com' or host.endswith('.rbxcdn.com')):
            raise ValueError('Client request redirected outside the supported HTTPS Roblox services')
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def emit(stage, **values):
    print('XYLAR_EVENT ' + json.dumps(dict(stage=stage, **values)), flush=True)


def safe_error(error):
    text = str(error)
    # Errors from Python/network tools must not copy credential-bearing lines.
    lines = [line for line in text.splitlines()
             if not re.search(r'cookie|ticket|token|authorization|password|keychain|roblosecurity|https?://.*[?]', line, re.I)]
    return '\n'.join(lines)[:1500] or type(error).__name__


def read_log_tail(path):
    try:
        with open(path, 'rb') as log:
            log.seek(max(0, os.fstat(log.fileno()).st_size - 65536))
            return log.read(65536).decode(errors='replace')
    except (OSError, TypeError):
        return ''


# Darling has no machdep.cpu.brand_string; Roblox then hands uninitialised
# bytes to its crash reporter, which dies on the invalid argument. The
# compatibility library answers that sysctl (see compat/xylar_compat.c).
CRASH_REPORTER = 'Failed to initialize crash reporter'


def game_failure(path, code):
    text = read_log_tail(path)
    # Return fixed explanations, never arbitrary Roblox logs/authentication data.
    # eglCreateWindowSurface failures also appear in sessions that run fine,
    # so they explain an exit only when nothing more specific is logged.
    if CRASH_REPORTER in text:
        return ('Roblox stopped while starting its crash reporter inside Darling, and the automatic '
                'repair did not fix it. The engine log is in Diagnostics.')
    if 'Cannot open mnt namespace' in text:
        return 'Darling could not open its private mount namespace. Restart the private session and check Linux namespace support.'
    if 'shellspawn' in text:
        return 'Darling could not reach its shellspawn socket. Verify the private prefix socket path is shorter than 108 bytes and check the Darling startup error.'
    if 'eglCreateWindowSurface failed' in text:
        return ('MacOBlox could not create the Roblox EGL window surface (0x300b). '
                'Check the X11/XWayland session and Flatpak graphics drivers, or check for a newer engine in Settings.')
    return f'Roblox/Darling exited with status {code}. Its private engine log is available in Diagnostics; no raw game log is copied into launcher history.'


def unpack_client(archive, target):
    """Validate paths and expanded size before extracting official client data."""
    with zipfile.ZipFile(archive) as z:
        members = z.infolist()
        if len(members) > 40000 or sum(m.file_size for m in members) > LIMIT:
            raise ValueError('Roblox archive exceeds the extraction limit')
        links = []
        paths = set()
        for m in members:
            p = PurePosixPath(m.filename)
            if not p.parts or p.is_absolute() or '..' in p.parts or '\\' in m.filename or '\0' in m.filename:
                raise ValueError('Unsafe path in Roblox archive')
            if p.parts[0] not in ('RobloxPlayer.app', '__MACOSX'):
                raise ValueError('Unexpected top-level entry in Roblox archive')
            if p in paths:
                raise ValueError('Duplicate entry in Roblox archive')
            paths.add(p)
            mode = m.external_attr >> 16
            if stat.S_ISLNK(mode):
                if m.file_size > 4096:
                    raise ValueError('Oversized symlink in Roblox archive')
                destination = z.read(m).decode('utf-8')
                if len(destination) > 4096 or Path(destination).is_absolute():
                    raise ValueError('Unsafe symlink in Roblox archive')
                resolved = (target / str(p.parent) / destination).resolve()
                if not resolved.is_relative_to(target.resolve()):
                    raise ValueError('Roblox archive symlink escapes its staging directory')
                links.append((p, destination))
        link_paths = {p for p, _ in links}
        for p in paths:
            if any(parent in link_paths for parent in p.parents):
                raise ValueError('Roblox archive writes through a symlink')
        for m in members:
            p = PurePosixPath(m.filename)
            if p in link_paths:
                continue
            dest = target / str(p)
            if m.is_dir():
                dest.mkdir(parents=True, exist_ok=True)
            else:
                dest.parent.mkdir(parents=True, exist_ok=True)
                with z.open(m) as source, open(dest, 'xb') as out:
                    shutil.copyfileobj(source, out, 1024 * 1024)
                dest.chmod((m.external_attr >> 16) & 0o777 or 0o644)
        for p, destination in links:
            dest = target / str(p)
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.symlink_to(destination)


def install(core, stage):
    version, upload = core.latest_version()
    if not re.fullmatch(r'version-[a-fA-F0-9]{8,64}', upload):
        raise ValueError('Roblox version service returned an unsupported build identifier')
    stage.mkdir(parents=True, exist_ok=False)
    try:
        archive = stage / 'RobloxPlayer.zip'
        url = core.DOWNLOAD_URL.format(upload=upload)
        if urllib.parse.urlparse(url).hostname != 'setup.rbxcdn.com':
            raise ValueError('Unsupported client download origin')
        req = urllib.request.Request(url, headers={'User-Agent': 'XylarBlox'})
        with urllib.request.urlopen(req, timeout=30) as response, open(archive, 'xb') as out:
            final = urllib.parse.urlparse(response.url)
            if final.scheme != 'https' or not (final.hostname or '').endswith('.rbxcdn.com'):
                raise ValueError('Roblox download redirected to an untrusted origin')
            total = int(response.headers.get('Content-Length') or 0)
            if total > LIMIT:
                raise ValueError('Roblox download exceeds the size limit')
            received = 0
            last = 0
            while chunk := response.read(1024 * 256):
                received += len(chunk)
                if received > LIMIT:
                    raise ValueError('Roblox download exceeds the size limit')
                out.write(chunk)
                if time.monotonic() - last >= 0.25:
                    emit('Downloading', received=received, total=total)
                    last = time.monotonic()
            if total and received != total:
                raise ValueError('Incomplete Roblox client download')
        emit('Downloading', received=received, total=total)
        emit('Validating client archive', detail='Checking paths, symlinks and expanded size')
        unpack = stage / 'unpack'
        unpack.mkdir()
        unpack_client(archive, unpack)
        bundle = unpack / 'RobloxPlayer.app'
        with open(bundle / 'Contents/Info.plist', 'rb') as f:
            info = plistlib.load(f)
        if info.get('CFBundleIdentifier') != 'com.roblox.RobloxPlayer':
            raise ValueError('Archive does not identify the official Roblox player')
        executable = bundle / 'Contents/MacOS/RobloxPlayer'
        with open(executable, 'rb') as f:
            if f.read(4) not in (b'\xcf\xfa\xed\xfe', b'\xca\xfe\xba\xbe', b'\xbe\xba\xfe\xca'):
                raise ValueError('Roblox executable has an unsupported Mach-O header')
        executable.chmod(executable.stat().st_mode | 0o100)
        flags = core.load_fast_flags()
        # XylarBlox's original-settings backup lives beside the flags file.
        flag_backup = core.FAST_FLAGS.with_name('ClientAppSettings.json.xylar-backup')
        try:
            saved_backup = flag_backup.read_bytes() if flag_backup.is_file() else None
        except OSError:
            saved_backup = None
        core.APP_BUNDLE.parent.mkdir(parents=True, exist_ok=True)
        core.BACKUPS.mkdir(parents=True, exist_ok=True)
        backup = core.BACKUPS / ('RobloxPlayer-' + str(time.time_ns()) + '.app')
        had_old = core.APP_BUNDLE.exists()
        if had_old:
            core.APP_BUNDLE.rename(backup)
        try:
            bundle.rename(core.APP_BUNDLE)
            if flags:
                core.save_fast_flags(flags)
            if saved_backup is not None:
                flag_backup.parent.mkdir(parents=True, exist_ok=True)
                flag_backup.write_bytes(saved_backup)
            record = stage / 'client.json'
            record.write_text(json.dumps({'version': info.get('CFBundleShortVersionString', version), 'build': upload}))
            record.replace(core.DATA_DIR / 'client.json')
        except BaseException:
            if core.APP_BUNDLE.exists():
                shutil.rmtree(core.APP_BUNDLE)
            if had_old:
                backup.rename(core.APP_BUNDLE)
            raise
        # Keep only the newest previous client for rollback; automatic updates
        # would otherwise accumulate a full Roblox copy per release.
        olds = sorted(core.BACKUPS.glob('RobloxPlayer-*.app'), key=lambda p: p.stat().st_mtime)
        for old in olds[:-1]:
            if old.is_dir() and not old.is_symlink():
                shutil.rmtree(old, ignore_errors=True)
        emit('Roblox installed', detail=str(core.installed_version() or version))
    finally:
        shutil.rmtree(stage, ignore_errors=True)


COMPAT_INSERT = 'export DYLD_INSERT_LIBRARIES="$shim_dir/libMacOBloxShims.dylib"'
SECRET = re.compile(r'cookie|ticket|token|authorization|password|keychain|roblosecurity|roblox://|roblox-player:|https?://\S*[?]', re.I)
# Log markers of real start-up progress, in order: (marker, step, label).
LAUNCH_STEPS = (
    ('libMacOBloxShims loaded', 3, 'Loading Roblox'),
    ('-[NSApplication run] entered', 4, 'Opening the Roblox window'),
    ('Running the crashpad handler main function', 5, 'Roblox is open'),
)
STEPS = 5
ATTEMPTS = 3


def cpu_brand():
    try:
        with open('/proc/cpuinfo', encoding='utf-8', errors='replace') as info:
            for line in info:
                if line.startswith('model name'):
                    return re.sub(r'[^\x20-\x7e]', '', line.split(':', 1)[1]).strip()[:120]
    except OSError:
        pass
    return ''


def enable_compat(core, dylib):
    """Loads libXylarCompat next to the upstream shim. Returns False when this
    engine's launch script differs from the reviewed one."""
    if not dylib.is_file() or COMPAT_INSERT not in core.LAUNCH_SCRIPT:
        return False
    core.LAUNCH_SCRIPT = core.LAUNCH_SCRIPT.replace(
        COMPAT_INSERT, COMPAT_INSERT[:-1] + ':$XYLAR_COMPAT_DYLIB"')
    upstream = core.RobloxSession.shim_variables

    def variables(self):
        return [*upstream(self), f'XYLAR_COMPAT_DYLIB=/Volumes/SystemRoot{dylib}',
                f'XYLAR_CPU_BRAND={cpu_brand()}']
    core.RobloxSession.shim_variables = variables
    return True


def progress(step, label, **values):
    print('XYLAR_EVENT ' + json.dumps(dict(stage='launch', step=step, steps=STEPS, label=label, **values)),
          file=sys.stderr, flush=True)


def log_line(line):
    line = ''.join(c for c in line if c.isprintable()).strip()
    if line and not SECRET.search(line):
        print('XYLAR_LOG ' + line[:400], file=sys.stderr, flush=True)


class LogFollower:
    """Streams new engine-log lines and reports start-up milestones."""

    def __init__(self, path):
        self.path, self.offset, self.pending, self.step = path, 0, b'', 2

    def read(self):
        try:
            with open(self.path, 'rb') as log:
                log.seek(self.offset)
                data = log.read(262144)
        except (OSError, TypeError):
            return
        self.offset += len(data)
        lines = (self.pending + data).split(b'\n')
        self.pending = lines.pop()[-8192:]
        for raw in lines:
            line = raw.decode(errors='replace')
            log_line(line)
            for marker, step, label in LAUNCH_STEPS:
                if step > self.step and marker in line:
                    self.step = step
                    progress(step, label)


def run_once(core, attempt):
    progress(1, 'Preparing the private Darling engine' if attempt == 1 else
             f'Repairing: starting Roblox again (attempt {attempt} of {ATTEMPTS})', attempt=attempt)
    session = core.RobloxSession(core.load_settings())
    try:
        session.start()
        progress(2, 'Starting Roblox')
        follower = LogFollower(session.log_path)
        while True:
            status = session.poll()
            follower.read()
            if status is not None:
                return status, session.log_path, follower.step
            time.sleep(0.5)
    finally:
        # Upstream finish only closes this session's audio/DNS resources. Never
        # call stop_roblox(), which scans processes beyond XylarBlox ownership.
        session.finish()


def launch(core, compat):
    if not core.installed_version() or not (core.APP_BUNDLE / 'Contents/MacOS/RobloxPlayer').is_file():
        raise RuntimeError('Roblox is not installed yet. Select Install Roblox in XylarBlox.')
    if not os.environ.get('DISPLAY'):
        raise RuntimeError('MacOBlox requires a working X11/XWayland display for Darling. No DISPLAY was provided by this desktop session.')
    if not enable_compat(core, compat):
        log_line('XylarBlox: compatibility library not loaded; this engine launch script is not the reviewed one.')
    for attempt in range(1, ATTEMPTS + 1):
        status, log_path, step = run_once(core, attempt)
        if status == 0:
            return
        # Automatic repair: a crash-reporter start-up failure before Roblox
        # opened is retried; any other exit is reported at once.
        if attempt < ATTEMPTS and step < STEPS and CRASH_REPORTER in read_log_tail(log_path):
            log_line(f'XylarBlox: Roblox crash reporter failed to start; repairing automatically ({attempt + 1}/{ATTEMPTS}).')
            continue
        raise RuntimeError(game_failure(log_path, status))


def main():
    root, profile, operation, stage, prefix = sys.argv[1:]
    root = Path(root)
    if not root.is_absolute() or not re.fullmatch(r'[a-zA-Z0-9_-]{1,64}', profile):
        raise ValueError('Invalid private runtime directory/profile')
    profile_root = root / 'profiles' / profile
    if not Path(prefix).is_absolute() or len(os.fsencode(str(Path(prefix) / 'var/run/shellspawn.sock'))) >= 108:
        raise ValueError('Private Darling socket path exceeds the Unix socket limit')
    for key, path in {'XDG_DATA_HOME': root / 'client', 'XDG_CONFIG_HOME': profile_root / 'config',
                      'XDG_CACHE_HOME': profile_root / 'cache', 'DPREFIX': Path(prefix)}.items():
        os.environ[key] = str(path)
    os.environ.update(MACOBLOX_NOROOT_LIB='/app/lib/macoblox/darling-noroot.so',
                      MACOBLOX_PID1_DYLIB='/app/lib/macoblox/launchd_pid1.dylib',
                      MACOBLOX_PREBUILT_SHIM='/app/lib/macoblox/shim')
    sys.path.insert(0, '/app/share/macoblox/launcher')
    urllib.request.install_opener(urllib.request.build_opener(HttpsRedirect()))
    from macoblox import core
    for required in ('latest_version', 'installed_version', 'RobloxSession', 'load_settings'):
        if not hasattr(core, required):
            raise RuntimeError('This MacOBlox engine version is incompatible with XylarBlox. Review the runtime release before updating.')
    # Client files are shared, logs are session/profile data. Avoid two
    # simultaneous profiles opening the same timestamp-named engine log.
    core.LOGS = profile_root / 'logs'
    if operation == 'install':
        target = Path(stage)
        if not target.is_relative_to(root) or target == root:
            raise ValueError('Client staging directory must be inside XylarBlox data')
        install(core, target)
    elif operation == 'launch':
        launch(core, root / 'compat' / 'libXylarCompat.dylib')
    else:
        raise ValueError('Unknown private engine operation')


if __name__ == '__main__':
    try:
        main()
    except Exception as error:
        print('XYLAR_ERROR ' + safe_error(error), file=sys.stderr, flush=True)
        sys.exit(1)
