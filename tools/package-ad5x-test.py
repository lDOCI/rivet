#!/usr/bin/env python3
"""Package the local AD5X build, never publish or connect to a printer."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import tarfile
import tempfile
import zipfile

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('update_zip', type=Path)
parser.add_argument('out', type=Path)
parser.add_argument('--revision', default='')
args = parser.parse_args()
spec = importlib.util.spec_from_file_location('installer', root / 'tools/ad5x-test/installer.py')
installer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(installer)
args.out.mkdir(parents=True, exist_ok=True)
if args.revision and (not args.revision.isalnum()):
    raise SystemExit('Revision must be alphanumeric')
archive = args.out / ('rivet-ad5x-test-installer' + ('-' + args.revision if args.revision else '') + '.tar.gz')
with tempfile.TemporaryDirectory() as work:
    bundle = Path(work) / 'rivet-ad5x-test'
    payload = bundle / 'payload'
    payload.mkdir(parents=True)
    files = {'rivet', 'rivet-watchdog', 'S80rivet', 'rivet.sha256', 'release_info.json'}
    with zipfile.ZipFile(args.update_zip) as z:
        if set(z.namelist()) != files or z.testzip() is not None:
            raise SystemExit('Unexpected or damaged AD5X update ZIP')
        for name in files:
            (payload / name).write_bytes(z.read(name))
    info = json.loads((payload / 'release_info.json').read_text())
    if info.get('asset_name') != 'rivet-ad5x.zip' or info.get('target') != 'mipsel-ad5x-linux-gnu':
        raise SystemExit('Not an AD5X MIPS update')
    for name in ('rivet', 'rivet-watchdog'):
        installer.elf(payload / name)
    if (payload / 'rivet.sha256').read_text().split()[0] != installer.digest(payload / 'rivet'):
        raise SystemExit('Incorrect Rivet checksum')
    for path in (root / 'tools/ad5x-test').iterdir():
        if path.name == 'init-wrapper.sh':
            shutil.copy2(path, payload / path.name)
        elif path.name in ('installer.py', 'launch.sh', 'install.sh', 'check.sh', 'return-guppy.sh', 'return-stock.sh', 'diagnose.sh', 'diagnostics.py', 'README.txt'):
            shutil.copy2(path, bundle / path.name)
    manifest = {'owner': installer.OWNER, 'version': info['version'], 'target': info['target'], 'published': False, 'installer_revision': args.revision or 'v1',
                'sha256': {p.name: installer.digest(p) for p in payload.iterdir()}}
    (bundle / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
    with tarfile.open(archive, 'w:gz') as tar:
        for path in sorted(bundle.rglob('*')):
            tar.add(path, arcname=str(path.relative_to(bundle.parent)), recursive=False)
(args.out / (archive.name + '.sha256')).write_text(installer.digest(archive) + '  ' + archive.name + '\n')
print(archive)
