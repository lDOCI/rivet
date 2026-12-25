#!/usr/bin/env python3
"""Local AD5X screen trial. No firmware flashing or update-manager registration."""
import argparse
from contextlib import contextmanager
import signal
import fcntl
import hashlib
import json
import os
import platform
import re
import shutil
import struct
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

OWNER = 'rivet-ad5x-local-test-v1'
FLAGS = {'guppy': 1, 'helix': 0, 'rivet': 0}


def api(method, params=None):
    url = 'http://127.0.0.1:7125/' + method
    data = None if params is None else json.dumps(params).encode()
    req = urllib.request.Request(url, data=data, headers={'Content-Type': 'application/json'})
    with urllib.request.urlopen(req, timeout=15) as response:
        value = json.load(response)
    if 'error' in value:
        raise RuntimeError(str(value['error']))
    return value['result']


def probe_snapshot():
    with urllib.request.urlopen('http://127.0.0.1:8010/snapshot', timeout=2) as response:
        data = response.read(2 * 1024 * 1024)
        return response.status == 200 and data.startswith(b'\xff\xd8') and data.endswith(b'\xff\xd9')


def elf(path):
    with path.open('rb') as stream:
        data = stream.read(52)
    if len(data) < 52 or data[:6] != b'\x7fELF\x01\x01' or struct.unpack_from('<H', data, 18)[0] != 8 or not struct.unpack_from('<I', data, 36)[0] & 0x400:
        raise RuntimeError('Expected MIPS32 little-endian NaN2008: ' + str(path))


def digest(path):
    h = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(65536), b''):
            h.update(chunk)
    return h.hexdigest()


def atomic(path, data, mode=None):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name('.' + path.name + '.rivet-tmp')
    with tmp.open('wb') as stream:
        stream.write(data)
        stream.flush()
        os.fsync(stream.fileno())
    os.chmod(str(tmp), mode if mode is not None else (path.stat().st_mode & 0o777 if path.exists() else 0o644))
    os.replace(str(tmp), str(path))


@contextmanager
def recovery_signals():
    previous = {sig: signal.signal(sig, signal.SIG_IGN) for sig in (signal.SIGINT, signal.SIGTERM)}
    try:
        yield
    finally:
        for sig, handler in previous.items():
            signal.signal(sig, handler)


def cleanup_stage(directory):
    # Only the bootstrap's uniquely named on-disk copy, never the retained recovery.
    if directory.parent == Path('/srv') and directory.name.startswith('rivet-ad5x-package.'):
        try:
            if json.loads((directory / 'manifest.json').read_text()).get('owner') == OWNER:
                shutil.rmtree(str(directory))
        except OSError:
            pass


class Trial:
    def __init__(self, root=Path('/'), request=api, runner=subprocess.run, machine=None, clock=time.monotonic, sleep=time.sleep, screen_probe=probe_snapshot):
        self.root, self.request, self.runner = root, request, runner
        self.machine = platform.machine() if machine is None else machine
        self.clock, self.sleep = clock, sleep
        self.screen_probe = screen_probe
        self.home = self.p('/srv/rivet-ad5x-test')
        self.live = self.p('/srv/rivet')
        self.variables = self.p('/opt/config/mod_data/variables.cfg')
        self.init = self.p('/etc/init.d/S80rivet')

    def p(self, name):
        return self.root / name.lstrip('/')

    def state(self):
        return json.loads((self.home / 'state.json').read_text())

    def save(self, state):
        atomic(self.home / 'state.json', (json.dumps(state, indent=2) + '\n').encode())

    def service(self, name, action):
        self.runner([str(self.p('/etc/init.d/' + name)), action], check=True, timeout=30, start_new_session=True)

    def running(self, binary):
        for proc in self.p('/proc').glob('[0-9]*'):
            try:
                if (proc / 'exe').resolve() == binary.resolve():
                    return True
            except OSError:
                pass
        return False

    def child_alive(self, pid):
        return pid.isdigit() and (self.p('/proc') / pid / 'exe').resolve() == (self.live / 'rivet').resolve()

    def terminate_owned(self, sig):
        for name in ('rivet-watchdog', 'rivet'):
            for proc in self.p('/proc').glob('[0-9]*'):
                try:
                    if (proc / 'exe').resolve() == self.live / name:
                        os.kill(int(proc.name), sig)
                except (OSError, ValueError):
                    pass

    def check_machine(self):
        if os.geteuid() != 0 and self.root == Path('/'):
            raise RuntimeError('Run as root')
        if not self.machine.lower().startswith('mips'):
            raise RuntimeError('This installer is only for MIPS AD5X')
        source = self.p('/usr/data/zmod/zmod/.shell/0.sh').read_text()
        for name, value in [('AD5X', '1'), ('AD5M', '0'), ('C5PRO', '0')]:
            if not re.search(r'^' + name + '=' + value + r'\s*$', source, re.M):
                raise RuntimeError('Cannot confirm Z-Mod AD5X model')
        if not self.p('/lib/ld-linux-mipsn8.so.1').exists():
            raise RuntimeError('Missing AD5X loader in this environment; use the launch.sh wrapper')

    def preflight(self, bundle):
        self.check_machine()
        if self.live.exists() or self.live.is_symlink():
            raise RuntimeError('/srv/rivet already exists; this trial does not overwrite existing installations')
        if self.home.is_symlink():
            raise RuntimeError('Unexpected trial-directory symlink')
        if self.home.exists():
            state = self.state()
            completed = state.get('phase') == 'returned' or (state.get('phase') == 'awaiting_native_reboot' and not self.display_off()) or (state.get('phase') == 'awaiting_guppy_reboot' and self.display_off())
            if state.get('owner') != OWNER or not completed:
                raise RuntimeError('An unfinished trial exists; run return-guppy.sh first')
        cfg = self.p('/opt/config/printer.cfg').read_text()
        native = not self.display_off()
        if native and not re.search(r'^\s*\[include\s+[^\]]*/mod\.cfg\]', cfg, re.M):
            raise RuntimeError('Cannot identify native/DISPLAY_OFF configuration')
        init = self.p('/etc/init.d/S80guppyscreen').read_text()
        if not all(token in init for token in ('rivet = 1', '/etc/init.d/S80rivet', '/srv/rivet/rivet')):
            raise RuntimeError('Update Z-Mod first: its screen launcher lacks Rivet support')
        guppy = self.p('/srv/guppyscreen/guppyscreen')
        if not guppy.is_file():
            raise RuntimeError('Install Guppy in Z-Mod first: it is required for recovery (the native screen may remain selected)')
        elf(guppy)
        if not native and not self.running(guppy):
            raise RuntimeError('Guppy must be running before this trial')
        values = self.variables.read_text()
        if any(re.search(r'^\s*' + name + r'\s*=\s*1\s*$', values, re.M) for name in ('helix', 'rivet')):
            raise RuntimeError('Select Guppy before installing')
        for conf in self.p('/opt/config').rglob('*.conf'):
            if re.search(r'^\s*\[update_manager\s+rivet\s*\]', conf.read_text(errors='replace'), re.M):
                raise RuntimeError('Disable the existing Rivet update-manager section before this local trial: ' + str(conf))
        snap = self.request('printer/objects/query?print_stats&idle_timeout')['status']
        if snap.get('print_stats', {}).get('state') not in ('standby', 'complete', 'cancelled') or snap.get('idle_timeout', {}).get('state') not in ('Idle', 'Ready'):
            raise RuntimeError('Wait until the printer is idle, with no print or pause')
        manifest = json.loads((bundle / 'manifest.json').read_text())
        if manifest.get('owner') != OWNER or manifest.get('target') != 'mipsel-ad5x-linux-gnu':
            raise RuntimeError('Incorrect installer manifest')
        expected = {'rivet', 'rivet-watchdog', 'S80rivet', 'release_info.json', 'rivet.sha256', 'init-wrapper.sh'}
        if {p.name for p in (bundle / 'payload').iterdir()} != expected:
            raise RuntimeError('Unexpected payload contents')
        for name in expected:
            path = bundle / 'payload' / name
            if path.is_symlink() or digest(path) != manifest['sha256'].get(name):
                raise RuntimeError('Payload checksum mismatch: ' + name)
        for name in ('rivet', 'rivet-watchdog'):
            elf(bundle / 'payload' / name)
        if self.init.exists() and not all(s in self.init.read_text() for s in ('/srv/rivet', 'S80rivet')):
            raise RuntimeError('Unknown existing S80rivet; refusing to replace it')
        needed = sum(p.stat().st_size for p in (bundle / 'payload').iterdir()) + 32 * 1024 * 1024
        if shutil.disk_usage(str(self.p('/srv'))).free < needed:
            raise RuntimeError('Not enough free space in Z-Mod')
        self.request('printer/gcode/script', {'script': 'CHECK_PRINT_PREPARED'})
        return manifest

    def display_off(self):
        return bool(re.search(r'^\s*\[include\s+[^\]]*display_off\.cfg\]', self.p('/opt/config/printer.cfg').read_text(), re.M))

    def flags(self, values, require_api=False):
        script = '\n'.join('SAVE_VARIABLE VARIABLE={} VALUE={}'.format(k, v) for k, v in values.items())
        try:
            self.request('printer/gcode/script', {'script': script})
            return
        except Exception:
            if require_api:
                raise
        # Recovery must also work if Moonraker/Klipper is offline. Change only
        # screen selection keys, preserving all other values written meanwhile.
        text = self.variables.read_text()
        for name, value in values.items():
            pat = r'^\s*' + name + r'\s*=.*$'
            line = '{} = {}'.format(name, value)
            if re.search(pat, text, re.M):
                text = re.sub(pat, line, text, flags=re.M)
            else:
                if not re.search(r'^\[Variables\]\s*$', text, re.M | re.I):
                    raise RuntimeError('Missing [Variables] section')
                text = re.sub(r'(^\[Variables\]\s*$)', lambda m: m.group(1) + '\n' + line, text, count=1, flags=re.M | re.I)
        atomic(self.variables, text.encode())

    def install(self, bundle, check=False):
        manifest = self.preflight(bundle)
        if check:
            print('CHECK OK: Z-Mod AD5X, {} screen, printer idle, payload valid. Nothing changed.'.format('Guppy' if self.display_off() else 'native (installation will reboot)'))
            return
        self.home.mkdir(exist_ok=True)
        # On a retry after a completed return, the current init is the new baseline.
        backup = self.home / 'S80rivet.before'
        if backup.exists():
            backup.unlink()
        state = {'owner': OWNER, 'initial_screen': 'guppy' if self.display_off() else 'native', 'phase': 'prepared', 'had_init': self.init.exists(), 'init_symlink': os.readlink(self.init) if self.init.is_symlink() else None, 'manifest': manifest}
        if self.init.exists():
            atomic(backup, self.init.read_bytes(), self.init.stat().st_mode & 0o777)
        atomic(self.home / 'installer.py', Path(__file__).read_bytes())
        self.save(state)  # Durable recovery metadata exists before changing anything live.
        try:
            self.live.mkdir()
            (self.live / '.ad5x-trial-owner').write_text(OWNER)
            for path in (bundle / 'payload').iterdir():
                if path.name != 'init-wrapper.sh':
                    shutil.copy2(str(path), str(self.live / path.name))
            for name in ('rivet', 'rivet-watchdog', 'S80rivet'):
                (self.live / name).chmod(0o755)
            wrapper = (bundle / 'payload/init-wrapper.sh').read_bytes()
            state['wrapper_sha256'] = hashlib.sha256(wrapper).hexdigest()
            self.save(state)
            atomic(self.init, wrapper, 0o755)
            if self.root == Path('/'):
                os.sync()
            # Recheck just before touching the active screen.
            self.request('printer/gcode/script', {'script': 'CHECK_PRINT_PREPARED'})
            if not self.display_off():
                state['phase'] = 'awaiting_reboot'
                self.save(state)
                print('Requesting Z-Mod DISPLAY_OFF RIVET=1; the printer will reboot. SSH may disconnect.', flush=True)
                try:
                    self.request('printer/gcode/script', {'script': 'DISPLAY_OFF GUPPY=0 HELIX=0 RIVET=1'})
                except (RuntimeError, urllib.error.HTTPError) as exc:
                    if not self.display_off():
                        state['phase'] = 'native_refused'
                        self.save(state)
                        raise RuntimeError('DISPLAY_OFF rejected: {}'.format(exc)) from exc
                    print('Mode already changed; check the screen after reboot.', file=sys.stderr)
                except (OSError, ValueError, KeyboardInterrupt) as exc:
                    # A dropped SSH/HTTP connection can mean reboot already began.
                    print('Transition unconfirmed: {}. Recovery retained. Check after reboot before retrying.'.format(exc), file=sys.stderr)
                return
            self.service('S80guppyscreen', 'stop')
            self.flags({'guppy': 0, 'helix': 0, 'rivet': 1}, require_api=True)
            self.service('S80rivet', 'start')
            start = self.clock()
            while self.clock() - start < 150:
                current = self.state()
                if current['phase'] == 'active':
                    break
                if current['phase'] in ('returned', 'returning', 'awaiting_guppy_reboot', 'awaiting_native_reboot'):
                    raise RuntimeError('Rivet failed its startup check; Guppy recovery was requested')
                self.sleep(1)
            else:
                raise RuntimeError('No startup confirmation from the trial monitor')
            print('Rivet trial is running. Return to Guppy: sh /usr/data/rivet-ad5x-test/return-guppy.sh')
        except BaseException:
            native = state['initial_screen'] == 'native' and not self.display_off()
            print('Installation failed; restoring previous screen.', file=sys.stderr)
            try:
                self.rollback('stock' if native else 'guppy')
            except Exception as recovery_error:
                print('Recovery could not finish: {}. Run return-guppy.sh again.'.format(recovery_error), file=sys.stderr)
            raise

    def handle_service(self, action):
        if action not in ('start', 'stop', 'restart', 'reload'):
            raise RuntimeError('Unknown screen service action')
        self.runner([str(self.live / 'S80rivet'), action], check=True, timeout=30)
        if action != 'stop':
            log = self.p('/opt/config/mod_data/log/rivet-trial-installer.log')
            log.parent.mkdir(parents=True, exist_ok=True)
            with log.open('ab') as stream:
                subprocess.Popen([sys.executable, str(self.home / 'installer.py'), 'monitor'], stdin=subprocess.DEVNULL, stdout=stream, stderr=stream, start_new_session=True, close_fds=True)

    def refresh_web_screen(self):
        try:
            return self._refresh_web_screen()
        except Exception as exc:
            # Even unreadable settings must not trigger a screen rollback.
            return {'state': 'error', 'detail': str(exc)}

    def _refresh_web_screen(self):
        # The Z-Mod capture daemon maps /dev/fb0 at startup. Reopen it only
        # after the new UI has initialized its framebuffer; keep WEB_SCREEN=0.
        values = self.variables.read_text()
        if re.search(r'^\s*web_screen\s*=\s*0\s*$', values, re.M):
            return {'state': 'disabled-by-user'}
        service = self.p('/etc/init.d/S71screen')
        if not service.is_file():
            return {'state': 'service-not-installed'}
        try:
            self.runner([str(service), 'restart'], check=False, timeout=30, start_new_session=True)
            detail = 'invalid JPEG'
            for _ in range(5):
                try:
                    if self.screen_probe():
                        return {'state': 'snapshot-ok'}
                except Exception as exc:
                    detail = str(exc)
                self.sleep(0.2)
            return {'state': 'snapshot-invalid', 'detail': detail}
        except Exception as exc:
            print('Web screen could not be refreshed: ' + str(exc), file=sys.stderr)
            return {'state': 'error', 'detail': str(exc)}

    def monitor(self):
        # Only one startup check, even if Z-Mod calls start twice during boot.
        with self.p('/run/rivet-ad5x-trial-health.lock').open('w') as lock:
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                return
            if self.state().get('phase') in ('returned', 'returning', 'awaiting_guppy_reboot', 'awaiting_native_reboot'):
                return
            try:
                self.healthy()
                web_screen = self.refresh_web_screen()
                print('Web screen: ' + json.dumps(web_screen), flush=True)
                state = self.state()
                state['web_screen'] = web_screen
                # Manual return may have completed during the check.
                if state['phase'] not in ('returned', 'returning', 'awaiting_guppy_reboot', 'awaiting_native_reboot'):
                    state['phase'] = 'active'
                    self.save(state)
            except Exception:
                print('Rivet startup check failed; returning to Guppy.', flush=True)
                self.rollback()
                raise

    def healthy(self):
        start, stable, last_pid = self.clock(), None, None
        while self.clock() - start < 100:
            try:
                pid = self.p('/run/rivet.child.pid').read_text().strip()
            except FileNotFoundError:
                pid = ''
            if self.child_alive(pid):
                if pid != last_pid:
                    stable = self.clock()
                if stable is not None and self.clock() - stable >= 30:
                    return
                last_pid = pid
            else:
                stable, last_pid = None, None
            self.sleep(1)
        raise RuntimeError('Rivet did not stay alive for 30 seconds; Guppy will be restored')

    def rollback(self, target='guppy'):
        with recovery_signals(), self.p('/run/rivet-ad5x-recovery.lock').open('w') as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            self._rollback(target)

    def ensure_guppy(self):
        # A stopped sleeping Rivet can leave the binary GPIO powered off.
        for light in self.p('/sys/class/backlight').glob('*'):
            try:
                if (light / 'max_brightness').read_text().strip() == '1':
                    (light / 'brightness').write_text('1')
                    (light / 'bl_power').write_text('0')
            except OSError as exc:
                print('Backlight warning: {}'.format(exc), file=sys.stderr)
        guppy = self.p('/srv/guppyscreen/guppyscreen')
        if not self.running(guppy):
            self.service('S80guppyscreen', 'start')
        consecutive = 0
        for _ in range(50):
            consecutive = consecutive + 1 if self.running(guppy) else 0
            if consecutive >= 3:
                return
            self.sleep(0.1)
        raise RuntimeError('Guppy did not start. Recovery retained; retry return-guppy.sh')

    def _rollback(self, target):
        self.check_machine()
        state = self.state()
        native_now = not self.display_off()
        if (target == 'stock') != native_now:
            snap = self.request('printer/objects/query?print_stats&idle_timeout')['status']
            if snap.get('print_stats', {}).get('state') not in ('standby', 'complete', 'cancelled') or snap.get('idle_timeout', {}).get('state') not in ('Idle', 'Ready'):
                raise RuntimeError('Screen-mode reboot is forbidden during a print, pause or motion')
            self.request('printer/gcode/script', {'script': 'CHECK_PRINT_PREPARED'})
        if state.get('owner') != OWNER:
            raise RuntimeError('No owned Rivet trial found')
        if state.get('phase') == 'returned' and target == 'guppy' and self.display_off():
            if self.running(self.p('/srv/guppyscreen/guppyscreen')):
                print('Already returned to Guppy.')
                return
        state['phase'] = 'returning'
        self.save(state)
        marker = self.live / '.ad5x-trial-owner'
        owned = self.live.exists() and marker.is_file() and marker.read_text() == OWNER
        if self.live.exists() and not owned:
            raise RuntimeError('Unowned /srv/rivet; recovery will not remove it')
        if owned:
            if self.running(self.live / 'rivet') or self.running(self.live / 'rivet-watchdog') or self.p('/run/rivet.pid').exists():
                try:
                    self.runner([str(self.live / 'S80rivet'), 'stop'], check=False, timeout=30, start_new_session=True)
                except Exception as exc:
                    print('Stop script warning: {}; checking actual processes.'.format(exc), file=sys.stderr)
            for _ in range(50):
                if not self.running(self.live / 'rivet') and not self.running(self.live / 'rivet-watchdog'):
                    break
                self.sleep(0.1)
            else:
                for sig in (signal.SIGTERM, signal.SIGKILL):
                    self.terminate_owned(sig)
                    for _ in range(20):
                        if not self.running(self.live / 'rivet') and not self.running(self.live / 'rivet-watchdog'):
                            break
                        self.sleep(0.1)
                if self.running(self.live / 'rivet') or self.running(self.live / 'rivet-watchdog'):
                    raise RuntimeError('Rivet has not stopped; refusing to start a second screen')
        if not native_now or target != 'stock' or state.get('initial_screen') != 'native':
            self.flags(FLAGS)
        if self.display_off():
            # Confirm a fallback before removing the trial or asking for reboot.
            self.ensure_guppy()
        if not self.init.exists() or hashlib.sha256(self.init.read_bytes()).hexdigest() == state.get('wrapper_sha256'):
            if state['had_init']:
                backup = self.home / 'S80rivet.before'
                if state.get('init_symlink'):
                    temporary = self.init.with_name('.S80rivet.restore-link')
                    if temporary.exists() or temporary.is_symlink():
                        temporary.unlink()
                    os.symlink(state['init_symlink'], temporary)
                    os.replace(temporary, self.init)
                else:
                    atomic(self.init, backup.read_bytes(), backup.stat().st_mode & 0o777)
            elif self.init.exists():
                self.init.unlink()
        if owned:
            shutil.rmtree(str(self.live))
        if target == 'stock':
            state['phase'] = 'awaiting_native_reboot' if self.display_off() else 'returned'
            self.save(state)
            if self.display_off():
                try:
                    self.request('printer/gcode/script', {'script': 'DISPLAY_ON'})
                except Exception:
                    if self.display_off():
                        state['phase'] = 'returned'
                        state['web_screen'] = self.refresh_web_screen()
                        self.save(state)
                        print('DISPLAY_ON unconfirmed. Guppy was started before the request.', file=sys.stderr)
                    raise
                print('Native-screen transition requested; Z-Mod will reboot.')
            else:
                print('Native-screen mode is already selected.')
            return
        if not self.display_off():
            state['phase'] = 'awaiting_guppy_reboot'
            self.save(state)
            self.request('printer/gcode/script', {'script': 'DISPLAY_OFF GUPPY=1 HELIX=0 RIVET=0'})
            print('Guppy transition requested; Z-Mod will reboot.')
            return
        state['web_screen'] = self.refresh_web_screen()
        state['phase'] = 'returned'
        self.save(state)
        print('Returned to Guppy. Rivet settings and logs were kept in mod_data.')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('action', choices=('install', 'check', 'return', 'return-stock', 'monitor', 'service'))
    parser.add_argument('service_action', nargs='?')
    args = parser.parse_args()
    signal.signal(signal.SIGTERM, lambda *_: (_ for _ in ()).throw(KeyboardInterrupt()))
    trial = Trial()
    if args.action == 'monitor':
        trial.monitor()
    elif args.action == 'service':
        trial.handle_service(args.service_action)
    elif args.action in ('return', 'return-stock'):
        try:
            trial.rollback('stock' if args.action == 'return-stock' else 'guppy')
        finally:
            cleanup_stage(Path(__file__).resolve().parent)
    else:
        bundle = Path(__file__).resolve().parent
        try:
            trial.install(bundle, check=args.action == 'check')
        finally:
            cleanup_stage(bundle)


if __name__ == '__main__':
    try:
        main()
    except KeyboardInterrupt:
        print('Interrupted; recovery was requested. See messages above.', file=sys.stderr)
        sys.exit(130)
    except Exception as exc:
        print('ERROR: ' + str(exc), file=sys.stderr)
        sys.exit(1)
