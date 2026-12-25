#!/usr/bin/env python3
"""Read status and short log tails. Never issue G-code or change device settings."""
import fcntl
import io
import json
import os
import platform
import struct
import subprocess
import tarfile
import time
import urllib.request
from pathlib import Path


def collect(root=Path('/'), request=None):
    p = lambda name: root / name.lstrip('/')
    def get(method, params=None):
        if request is not None:
            return request(method, params)
        data = json.dumps(params).encode() if params is not None else None
        req = urllib.request.Request('http://127.0.0.1:7125/' + method, data=data, headers={'Content-Type':'application/json'})
        with urllib.request.urlopen(req, timeout=15) as result:
            return json.load(result)
    files = {}
    def read(name):
        try:
            return p(name).read_text(errors='replace')[:16384]
        except OSError as exc:
            return str(exc)
    report = {'time_utc':time.strftime('%Y-%m-%dT%H:%M:%SZ',time.gmtime()),'machine':platform.machine(),'backlights':{},'framebuffer_sysfs':{}}
    for path in p('/sys/class/backlight').glob('*'):
        report['backlights'][path.name] = {name:read(str(path.relative_to(root))+'/'+name) for name in ('brightness','actual_brightness','max_brightness','bl_power','type')}
    for name in ('name','virtual_size','bits_per_pixel','mode','pan','blank'):
        report['framebuffer_sysfs'][name] = read('/sys/class/graphics/fb0/'+name)
    for path in ('/usr/data/zmod/zmod/version.txt','/usr/data/zmod/zmod/version_5x.txt','/etc/os-release'):
        report[path] = read(path)
    text=read('/opt/config/mod_data/variables.cfg')
    import re
    report['screen_flags']={name:(re.search(r'^\s*'+name+r'\s*=\s*(\d+)\s*$',text,re.M).group(1) if re.search(r'^\s*'+name+r'\s*=\s*(\d+)\s*$',text,re.M) else None) for name in ('web_screen','guppy','rivet','helix')}
    report['screen_processes']=[]
    for proc in p('/proc').glob('[0-9]*'):
        try:
            exe=str((proc/'exe').resolve())
            if Path(exe).name in ('screen','nginx','zmod_httpd','rivet'):
                report['screen_processes'].append({'pid':proc.name,'exe':exe})
        except OSError:pass
    report['init_script'] = {'is_symlink':p('/etc/init.d/S80rivet').is_symlink(),'link':os.readlink(p('/etc/init.d/S80rivet')) if p('/etc/init.d/S80rivet').is_symlink() else None}
    try:
        fd=os.open(str(p('/dev/fb0')),os.O_RDONLY)
        try:
            buf=bytearray(160)
            fcntl.ioctl(fd,0x4600,buf,True)  # FBIOGET_VSCREENINFO, read only.
            fields=struct.unpack_from('=20I',buf)
            keys=('xres','yres','xres_virtual','yres_virtual','xoffset','yoffset','bits_per_pixel','grayscale','red_offset','red_length','red_msb','green_offset','green_length','green_msb','blue_offset','blue_length','blue_msb','alpha_offset','alpha_length','alpha_msb')
            report['framebuffer_ioctl']=dict(zip(keys,fields))
        finally:os.close(fd)
    except OSError as exc:report['framebuffer_ioctl_error']=str(exc)
    try:
        response=get('printer/objects/list')
        available=response.get('result',response).get('objects',[])
        objects={n:None for n in available if n in ('zmod_color','zmod_ifs','AFC') or n.startswith('AFC_lane ')}
        objects.update({'print_stats':['state','filename'],'extruder':['temperature','target']})
        report['object_list']=available
        report['ifs_status']=get('printer/objects/query',{'objects':objects})
    except Exception as exc:report['moonraker_error']=str(exc)
    for name in ('rivet.log','rivet-console.log','rivet-trial-installer.log'):
        path=p('/opt/config/mod_data/log/'+name)
        try:
            with path.open('rb') as stream:
                stream.seek(max(0,path.stat().st_size-262144))
                files[name]=stream.read(262144)
        except OSError as exc:files[name+'.missing.txt']=str(exc).encode()
    state=p('/srv/rivet-ad5x-test/state.json')
    if state.exists():files['trial-state.json']=state.read_bytes()
    files['status.json']=(json.dumps(report,indent=2,ensure_ascii=False)+'\n').encode()
    return files


def main():
    archive=Path('/tmp/rivet-ad5x-diagnostics.tar.gz')
    with tarfile.open(str(archive),'w:gz') as tar:
        for name,data in collect().items():
            info=tarfile.TarInfo(name);info.size=len(data);info.mtime=int(time.time())
            tar.addfile(info,io.BytesIO(data))
    print(str(archive))


if __name__=='__main__':main()
