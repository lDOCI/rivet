import hashlib
import importlib.util
import json
from pathlib import Path
import struct
import tempfile
import subprocess
import signal
import os
import unittest

spec = importlib.util.spec_from_file_location('trial', Path(__file__).with_name('installer.py'))
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


def elf():
    data = bytearray(52)
    data[:6] = b'\x7fELF\x01\x01'
    struct.pack_into('<H', data, 18, 8)
    struct.pack_into('<I', data, 36, 0x70001407)
    return bytes(data)


class InstallerTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.calls = []
        self.state = 'standby'
        self.idle = 'Ready'
        self.fail_start = False
        self.offline = False
        self.trial = m.Trial(self.root, self.api, self.run_service, machine='mips')
        self.trial.running = lambda path: path.name == 'guppyscreen'
        self.put('/usr/data/zmod/zmod/.shell/0.sh', 'AD5M=0\nAD5X=1\nC5PRO=0\n')
        self.put('/opt/config/printer.cfg', '[include ./mod/display_off.cfg]\n')
        self.put('/opt/config/mod_data/variables.cfg', '[Variables]\nguppy = 1\nhelix = 0\nrivet = 0\nprint_leveling = 1\n')
        self.put('/etc/init.d/S80guppyscreen', 'rivet = 1 /etc/init.d/S80rivet /srv/rivet/rivet')
        self.put('/etc/init.d/S80rivet', '# original /srv/rivet/S80rivet\n')
        self.original = self.trial.init.read_bytes()
        self.put('/lib/ld-linux-mipsn8.so.1', b'loader')
        self.put('/srv/guppyscreen/guppyscreen', elf())
        self.trial.p('/proc').mkdir()
        self.trial.p('/run').mkdir()
        self.bundle = self.root / 'bundle'
        payload = self.bundle / 'payload'
        payload.mkdir(parents=True)
        for name in ('rivet', 'rivet-watchdog'):
            (payload / name).write_bytes(elf())
        for name in ('S80rivet', 'rivet.sha256', 'release_info.json', 'init-wrapper.sh'):
            (payload / name).write_text('# test payload ' + name)
        manifest = {'owner': m.OWNER, 'target': 'mipsel-ad5x-linux-gnu', 'sha256': {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in payload.iterdir()}}
        (self.bundle / 'manifest.json').write_text(json.dumps(manifest))

    def put(self, path, text):
        p = self.trial.p(path)
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(text if isinstance(text, bytes) else text.encode())

    def api(self, method, params=None):
        self.calls.append((method, params))
        if self.offline:
            raise OSError('Moonraker unavailable')
        if method.startswith('printer/objects'):
            return {'status': {'print_stats': {'state': self.state}, 'idle_timeout': {'state': self.idle}}}
        script = params['script']
        for line in script.splitlines():
            if line.startswith('SAVE_VARIABLE'):
                args = dict(p.split('=', 1) for p in line.split()[1:])
                values = self.trial.variables.read_text()
                values = m.re.sub(r'^' + args['VARIABLE'] + r' = .*$', args['VARIABLE'] + ' = ' + args['VALUE'], values, flags=m.re.M)
                self.trial.variables.write_text(values)
        return {}

    def run_service(self, args, **kwargs):
        self.calls.append(tuple(args))
        if args == [str(self.trial.init), 'start']:
            if self.fail_start:
                raise RuntimeError('cannot start Rivet')
            value = self.trial.state()
            value['phase'] = 'active'
            self.trial.save(value)

    def test_check_changes_no_files_or_services(self):
        before = {p.relative_to(self.root): p.read_bytes() for p in self.root.rglob('*') if p.is_file()}
        self.trial.install(self.bundle, check=True)
        after = {p.relative_to(self.root): p.read_bytes() for p in self.root.rglob('*') if p.is_file()}
        self.assertEqual(before, after)
        self.assertFalse(any(isinstance(c, tuple) and len(c) == 2 and c[-1] in ('start', 'stop') for c in self.calls))

    def test_install_and_return_preserve_new_print_preferences_and_original_init(self):
        self.trial.install(self.bundle)
        self.assertTrue(self.trial.live.exists())
        self.trial.variables.write_text(self.trial.variables.read_text().replace('print_leveling = 1', 'print_leveling = 0'))
        self.trial.rollback()
        self.assertFalse(self.trial.live.exists())
        self.assertEqual(self.trial.init.read_bytes(), self.original)
        self.assertIn('print_leveling = 0', self.trial.variables.read_text())
        self.assertIn('guppy = 1', self.trial.variables.read_text())
        self.assertIn('rivet = 0', self.trial.variables.read_text())
        self.assertEqual(self.trial.state()['phase'], 'returned')
        self.trial.rollback()  # Idempotent.

    def test_failed_first_start_automatically_restores_guppy(self):
        self.fail_start = True
        with self.assertRaises(RuntimeError):
            self.trial.install(self.bundle)
        self.assertEqual(self.trial.state()['phase'], 'returned')
        self.assertEqual(self.trial.init.read_bytes(), self.original)
        self.assertFalse(self.trial.live.exists())

    def test_native_install_stages_before_official_reboot_without_starting_rivet(self):
        self.put('/opt/config/printer.cfg', '[include ./mod/mod.cfg]\n')
        self.trial.running = lambda path: False
        self.trial.install(self.bundle)
        self.assertEqual(self.trial.state()['phase'], 'awaiting_reboot')
        self.assertTrue(self.trial.live.exists())
        self.assertIn(('printer/gcode/script', {'script': 'DISPLAY_OFF GUPPY=0 HELIX=0 RIVET=1'}), self.calls)
        self.assertFalse(any(c == (str(self.trial.init), 'start') for c in self.calls))

    def test_native_lost_reboot_response_keeps_recovery_package(self):
        original = self.trial.request
        def request(method, params=None):
            if params and params.get('script', '').startswith('DISPLAY_OFF'):
                raise OSError('reboot disconnected SSH')
            return original(method, params)
        self.trial.request = request
        self.put('/opt/config/printer.cfg', '[include ./mod/mod.cfg]\n')
        self.trial.install(self.bundle)
        self.assertEqual(self.trial.state()['phase'], 'awaiting_reboot')
        self.assertTrue((self.trial.home / 'installer.py').exists())

    def test_return_from_native_uses_official_guppy_transition(self):
        self.put('/opt/config/printer.cfg', '[include ./mod/mod.cfg]\n')
        self.trial.install(self.bundle)
        self.trial.rollback()
        self.assertEqual(self.trial.state()['phase'], 'awaiting_guppy_reboot')
        self.assertFalse(self.trial.live.exists())
        self.assertIn(('printer/gcode/script', {'script': 'DISPLAY_OFF GUPPY=1 HELIX=0 RIVET=0'}), self.calls)
        self.assertFalse(any(c == (str(self.trial.p('/etc/init.d/S80guppyscreen')), 'start') for c in self.calls))

    def test_return_stock_uses_display_on_with_guppy_available(self):
        self.trial.install(self.bundle)
        self.trial.rollback('stock')
        self.assertIn(('printer/gcode/script', {'script': 'DISPLAY_ON'}), self.calls)
        self.assertEqual(self.trial.state()['phase'], 'awaiting_native_reboot')
        self.assertFalse(self.trial.live.exists())

    def test_rejected_display_off_restores_native_without_second_transition(self):
        self.put('/opt/config/printer.cfg', '[include ./mod/mod.cfg]\n')
        def reject(method, params=None):
            if (params or {}).get('script', '').startswith('DISPLAY_OFF'):
                raise RuntimeError('refused')
            return self.api(method, params)
        self.trial.request = reject
        with self.assertRaisesRegex(RuntimeError, 'DISPLAY_OFF rejected'):
            self.trial.install(self.bundle)
        self.assertFalse(self.trial.live.exists())
        self.assertEqual(self.trial.init.read_bytes(), self.original)
        self.assertFalse(any('DISPLAY_' in str(c) for c in self.calls))
        self.trial.preflight(self.bundle)

    def test_rejected_display_on_has_running_guppy_and_awake_gpio(self):
        self.trial.install(self.bundle)
        for key, value in [('brightness','0'),('bl_power','4'),('max_brightness','1')]:
            self.put('/sys/class/backlight/gpio/'+key, value)
        self.put('/sys/class/backlight/pwm/max_brightness','255')
        self.put('/sys/class/backlight/pwm/brightness','80')
        start = (str(self.trial.p('/etc/init.d/S80guppyscreen')), 'start')
        self.trial.running = lambda path: path.name == 'guppyscreen' and start in self.calls
        def reject(method, params=None):
            if (params or {}).get('script') == 'DISPLAY_ON':
                self.assertIn(start, self.calls)
                raise RuntimeError('refused')
            return self.api(method, params)
        self.trial.request = reject
        with self.assertRaisesRegex(RuntimeError, 'refused'):
            self.trial.rollback('stock')
        self.assertEqual(self.trial.state()['phase'], 'returned')
        self.assertEqual(self.trial.p('/sys/class/backlight/gpio/bl_power').read_text(),'0')
        self.assertEqual(self.trial.p('/sys/class/backlight/gpio/brightness').read_text(),'1')
        self.assertEqual(self.trial.p('/sys/class/backlight/pwm/brightness').read_text(),'80')

    def test_missing_guppy_process_does_not_remove_trial(self):
        self.trial.install(self.bundle)
        self.trial.running = lambda path: False
        self.trial.sleep = lambda seconds: None
        with self.assertRaisesRegex(RuntimeError, 'Guppy did not start'):
            self.trial.rollback('stock')
        self.assertTrue(self.trial.live.exists())
        self.assertFalse(any('DISPLAY_ON' in str(c) for c in self.calls))

    def test_missing_web_settings_do_not_trigger_rollback(self):
        self.trial.install(self.bundle)
        self.trial.healthy = lambda: None
        self.trial.variables.unlink()
        self.trial.monitor()
        self.assertEqual(self.trial.state()['phase'], 'active')
        self.assertEqual(self.trial.state()['web_screen']['state'], 'error')

    def test_cannot_start_guppy_while_rivet_still_holds_the_screen(self):
        self.trial.install(self.bundle)
        self.trial.running = lambda path: path.name == 'rivet'
        self.trial.sleep = lambda seconds: None
        self.calls.clear()
        with self.assertRaises(RuntimeError): self.trial.rollback()
        self.assertFalse(any(c == (str(self.trial.p('/etc/init.d/S80guppyscreen')), 'start') for c in self.calls))
        self.assertTrue(self.trial.live.exists())

    def test_native_reboot_return_is_refused_before_any_mutation_while_printing(self):
        self.trial.install(self.bundle)
        self.state = 'printing'
        self.calls.clear()
        before = self.trial.variables.read_bytes()
        with self.assertRaises(RuntimeError): self.trial.rollback('stock')
        self.assertEqual(self.trial.variables.read_bytes(), before)
        self.assertTrue(self.trial.live.exists())
        self.assertFalse(any(c == ('printer/gcode/script', {'script': 'DISPLAY_ON'}) for c in self.calls))

    def test_recovery_after_interruption_before_init_was_installed(self):
        self.trial.home.mkdir()
        m.atomic(self.trial.home / 'S80rivet.before', self.original)
        self.trial.save({'owner': m.OWNER, 'phase': 'prepared', 'had_init': True})
        self.trial.live.mkdir()
        (self.trial.live / '.ad5x-trial-owner').write_text(m.OWNER)
        self.trial.init.unlink()  # No trial start script has been placed yet.
        self.trial.rollback()
        self.assertEqual(self.trial.state()['phase'], 'returned')
        self.assertFalse(self.trial.live.exists())
        self.assertEqual(self.trial.init.read_bytes(), self.original)

    def test_symlink_is_replaced_without_changing_target_and_restored_as_link(self):
        target = self.trial.p('/usr/data/zmod/zmod/.shell/root/S80rivet')
        self.put('/usr/data/zmod/zmod/.shell/root/S80rivet', self.original)
        self.trial.init.unlink()
        relative = os.path.relpath(target, self.trial.init.parent)
        self.trial.init.symlink_to(relative)
        self.trial.install(self.bundle)
        self.assertFalse(self.trial.init.is_symlink())
        self.assertEqual(target.read_bytes(), self.original)
        self.trial.rollback()
        self.assertTrue(self.trial.init.is_symlink())
        self.assertEqual(os.readlink(self.trial.init), relative)
        self.assertEqual(target.read_bytes(), self.original)

    def test_keyboard_interrupt_rolls_back_even_when_stop_returns_one(self):
        original = self.trial.runner
        def runner(args, **kw):
            if args == [str(self.trial.init), 'start']:
                self.put('/run/rivet.pid', '42')
                raise KeyboardInterrupt()
            if args == [str(self.trial.live / 'S80rivet'), 'stop']:
                self.assertFalse(kw['check'])
                self.assertTrue(kw['start_new_session'])
                return subprocess.CompletedProcess(args,1)
            return original(args, **kw)
        self.trial.runner = runner
        with self.assertRaises(KeyboardInterrupt): self.trial.install(self.bundle)
        self.assertEqual(self.trial.state()['phase'],'returned')
        self.assertFalse(self.trial.live.exists())
        self.assertIn('guppy = 1',self.trial.variables.read_text())

    def test_recovery_ignores_a_second_sigint_then_restores_handler(self):
        before = signal.getsignal(signal.SIGINT)
        with m.recovery_signals():
            os.kill(os.getpid(),signal.SIGINT)
        self.assertEqual(signal.getsignal(signal.SIGINT),before)

    def test_bootstrap_copies_into_chroot_when_usr_data_is_not_shared(self):
        source = Path(__file__).with_name('launch.sh').read_text()
        mod = self.root/'zmod'
        (mod/'bin').mkdir(parents=True)
        (mod/'srv').mkdir()
        (mod/'bin/sh').write_text('#!/bin/sh\n')
        (mod/'bin/sh').chmod(0o755)
        source=source.replace('MOD=/usr/data/.mod/.zmod','MOD='+str(mod))
        (self.bundle/'launch.sh').write_text(source)
        (self.bundle/'installer.py').write_text('# marker\n')
        bindir=self.root/'commands';bindir.mkdir()
        fake=bindir/'chroot'
        fake.write_text('#!/bin/sh\nprintf "%s\\n" "$@" > "$ARG_LOG"\n')
        fake.chmod(0o755)
        env=dict(os.environ,PATH=str(bindir)+':'+os.environ['PATH'],ARG_LOG=str(self.root/'args'))
        subprocess.run(['sh',str(self.bundle/'launch.sh'),'check'],env=env,check=True)
        copies=list((mod/'srv').glob('rivet-ad5x-package.*'))
        self.assertEqual(len(copies),1)
        self.assertEqual((copies[0]/'installer.py').read_text(),'# marker\n')
        self.assertIn('/srv/'+copies[0].name+'/installer.py',(self.root/'args').read_text())

    def test_new_recovery_uses_package_code_instead_of_retained_old_installer(self):
        source = Path(__file__).with_name('launch.sh').read_text()
        mod = self.root/'zmod'
        (mod/'bin').mkdir(parents=True);(mod/'srv').mkdir()
        (mod/'bin/sh').write_text('#!/bin/sh\n');(mod/'bin/sh').chmod(0o755)
        (self.bundle/'launch.sh').write_text(source.replace('MOD=/usr/data/.mod/.zmod','MOD='+str(mod)))
        (self.bundle/'installer.py').write_text('# new recovery\n')
        bindir=self.root/'commands';bindir.mkdir()
        fake=bindir/'chroot';fake.write_text('#!/bin/sh\nprintf "%s\\n" "$@" > "$ARG_LOG"\n');fake.chmod(0o755)
        env=dict(os.environ,PATH=str(bindir)+':'+os.environ['PATH'],ARG_LOG=str(self.root/'args'))
        subprocess.run(['sh',str(self.bundle/'launch.sh'),'return'],env=env,check=True)
        copy=next((mod/'srv').glob('rivet-ad5x-package.*'))
        self.assertEqual((copy/'installer.py').read_text(),'# new recovery\n')
        self.assertFalse((copy/'payload').exists())
        self.assertNotIn('/srv/rivet-ad5x-test/installer.py',(self.root/'args').read_text())

    def test_diagnostics_query_only_and_preserve_files(self):
        spec=importlib.util.spec_from_file_location('diagnostics',Path(__file__).with_name('diagnostics.py'))
        module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
        self.put('/sys/class/backlight/gpio/max_brightness','1')
        self.put('/sys/class/backlight/gpio/brightness','1')
        self.put('/opt/config/mod_data/log/rivet.log',b'X'*300000)
        methods=[]
        def request(method,params=None):
            methods.append(method)
            if method.endswith('list'):return {'result':{'objects':['zmod_color','zmod_ifs']}}
            return {'result':{'status':{'zmod_color':{'ifs':True,'slots':[]}}}}
        before={p:p.read_bytes() for p in self.root.rglob('*') if p.is_file()}
        files=module.collect(self.root,request)
        self.assertEqual(before,{p:p.read_bytes() for p in self.root.rglob('*') if p.is_file()})
        self.assertEqual(len(files['rivet.log']),262144)
        status=json.loads(files['status.json'])
        self.assertEqual(status['backlights']['gpio']['max_brightness'],'1')
        self.assertTrue(all('gcode' not in name for name in methods))

    def test_web_capture_is_reopened_after_ui_start_and_respects_disabled_setting(self):
        self.put('/etc/init.d/S71screen','#!/bin/sh\n')
        self.trial.screen_probe=lambda:True
        self.assertEqual(self.trial.refresh_web_screen()['state'],'snapshot-ok')
        self.assertIn((str(self.trial.p('/etc/init.d/S71screen')),'restart'),self.calls)
        self.calls.clear()
        self.trial.variables.write_text(self.trial.variables.read_text()+'web_screen = 0\n')
        self.assertEqual(self.trial.refresh_web_screen()['state'],'disabled-by-user')
        self.assertEqual(self.calls,[])

    def test_optional_web_failure_keeps_the_working_ui(self):
        self.trial.install(self.bundle)
        self.put('/etc/init.d/S71screen','#!/bin/sh\n')
        self.trial.screen_probe=lambda:False
        self.trial.sleep=lambda _:None
        self.trial.healthy=lambda:None
        self.trial.monitor()
        self.assertEqual(self.trial.state()['phase'],'active')
        self.assertEqual(self.trial.state()['web_screen']['state'],'snapshot-invalid')
        self.assertTrue(self.trial.live.exists())

    def test_return_without_moonraker_updates_only_screen_keys(self):
        self.trial.install(self.bundle)
        self.offline = True
        self.trial.rollback()
        self.assertIn('print_leveling = 1', self.trial.variables.read_text())
        self.assertIn('rivet = 0', self.trial.variables.read_text())

    def test_reject_arm_wrong_model_busy_payload_damage_and_existing_updater(self):
        self.trial.machine = 'armv7l'
        with self.assertRaises(RuntimeError): self.trial.preflight(self.bundle)
        self.trial.machine = 'mips'
        self.put('/usr/data/zmod/zmod/.shell/0.sh', 'AD5M=1\nAD5X=0\nC5PRO=0\n')
        with self.assertRaises(RuntimeError): self.trial.preflight(self.bundle)
        self.put('/usr/data/zmod/zmod/.shell/0.sh', 'AD5M=0\nAD5X=1\nC5PRO=0\n')
        for state in ('printing', 'paused', 'error'):
            self.state = state
            with self.assertRaises(RuntimeError): self.trial.preflight(self.bundle)
        self.state = 'standby'
        self.idle = 'Printing'
        with self.assertRaises(RuntimeError): self.trial.preflight(self.bundle)
        self.idle = 'Ready'
        self.put('/opt/config/mod_data/user.moonraker.conf', '[update_manager rivet]\nrepo: lDOCI/rivet\n')
        with self.assertRaises(RuntimeError): self.trial.preflight(self.bundle)
        self.trial.p('/opt/config/mod_data/user.moonraker.conf').unlink()
        (self.bundle / 'payload/rivet').write_bytes(b'broken')
        with self.assertRaises(RuntimeError): self.trial.preflight(self.bundle)
        self.assertFalse(self.trial.home.exists())

    def test_monitor_failure_after_reboot_returns_to_guppy(self):
        self.put('/opt/config/printer.cfg', '[include ./mod/mod.cfg]\n')
        self.trial.install(self.bundle)
        self.put('/opt/config/printer.cfg', '[include ./mod/display_off.cfg]\n')
        self.trial.healthy = lambda: (_ for _ in ()).throw(RuntimeError('crash loop'))
        with self.assertRaises(RuntimeError): self.trial.monitor()
        self.assertEqual(self.trial.state()['phase'], 'returned')

    def test_health_needs_same_real_child_for_30_seconds(self):
        now = [0]
        self.trial.clock = lambda: now[0]
        self.trial.sleep = lambda seconds: now.__setitem__(0, now[0] + seconds)
        self.put('/run/rivet.child.pid', '42')
        self.trial.child_alive = lambda pid: now[0] >= 5 and pid == '42'
        self.trial.healthy()
        self.assertEqual(now[0], 35)


if __name__ == '__main__':
    unittest.main()
