"""Read-only prerequisites plus isolated build receipt; never boots or changes saves."""
from pathlib import Path
import subprocess, os, json, hashlib, datetime
ROOT=Path(__file__).resolve().parents[2]
OUT=Path(__file__).resolve().parent
os.chdir(ROOT)
records=[]
def run(name,args,cwd=ROOT,timeout=120,env=None):
    start=datetime.datetime.now().astimezone().isoformat()
    try:
        p=subprocess.run(args,cwd=cwd,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=timeout)
        text=p.stdout.decode('utf-8','replace'); code=p.returncode
    except subprocess.TimeoutExpired as e:
        text=(e.stdout or b'').decode('utf-8','replace')+'\nTIMEOUT: no success claimed';code='timeout'
    except OSError as e: text=str(e);code='not-started'
    (OUT/(name+'.log')).write_text(text,encoding='utf-8')
    records.append(dict(name=name,args=args,cwd=str(cwd),start=start,exit_code=code,log=name+'.log'))
    print(name,code,text[-1800:],flush=True)
run('revision',['git','status','--porcelain=v1'])
run('head',['git','rev-parse','HEAD'])
run('integration-head',['git','rev-parse','integ/r267'])
run('versions',['powershell.exe','-NoProfile','-Command',"$PSVersionTable; Get-CimInstance Win32_OperatingSystem | Select Caption,Version,BuildNumber; Get-CimInstance Win32_Processor | Select Name,NumberOfLogicalProcessors; Get-CimInstance Win32_VideoController | Select Name,DriverVersion; Get-CimInstance Win32_Process -Filter \"Name='kyty_emulator.exe'\" | Select ProcessId,ExecutablePath; Get-Command rustc,cargo,cmake,py,pwsh,cl,glslangValidator,vulkaninfo -ErrorAction SilentlyContinue | Select Name,Source"])
for name,args in [('rustc',['rustc','-Vv']),('cargo',['cargo','-V']),('cmake',['cmake','--version'])]: run(name,args)
paths=['D:/SkylineVice/_decomp/ps5-retail/eboot.elf','G:/PS5DumpV1-002/EP1004-PPSA38500_00-GRANDTHEFTAUTO00-A0102-V0102.pkg','D:/SkylineVice/target/kyty/build/kyty_emulator.exe','D:/SkylineVice-wt/integ/tools/census/boundary_coverage.py','D:/VulkanSDK/1.4.363.1/Bin/VkLayer_khronos_validation.dll']
manifest={'time':datetime.datetime.now().astimezone().isoformat(),'prerequisites':[],'saves':[]}
for name in paths:
    p=Path(name); row={'path':name,'exists':p.is_file()}
    if p.is_file():
        row['size']=p.stat().st_size
        if p.suffix!='.pkg': row['sha256']=hashlib.sha256(p.read_bytes()).hexdigest()
    manifest['prerequisites'].append(row)
for base in ['D:/SkylineVice/target/kyty-run/_SaveData/PPSA38500','D:/SkylineVice/target/kyty-run/_SaveData.own-full/PPSA38500']:
    root=Path(base)
    for rel in ['sce_sdmemory/1000/memory.dat','SAVEDATASARC0001/SARC0001','SAVEDATASARC0000/SARC0000','SAVEDATAPlayer/Player','SAVEDATASettingsProfileSettings/SettingsProfileSettings']:
        p=root/rel; row={'path':str(p),'exists':p.is_file()}
        if p.is_file():
            b=p.read_bytes();row.update(size=len(b),sha256=hashlib.sha256(b).hexdigest(),magic=b[:4].decode('ascii','replace'),mtime_ns=p.stat().st_mtime_ns)
        manifest['saves'].append(row)
(OUT/'manifest-before.json').write_text(json.dumps(manifest,indent=2),encoding='utf-8')
cleanenv=os.environ.copy()
for key in ['PYTHONPATH','PYTHONHOME']:cleanenv.pop(key,None)
run('save-verification',['py','-3.12','-B','D:/SkylineVice/.worktrees/t_a185022c/tools/boot/verify_save_set.py','D:/SkylineVice/target/kyty-run/_SaveData/PPSA38500','--json'],env=cleanenv)
run('boundary-gate',['py','-3.12','D:/SkylineVice-wt/integ/tools/census/boundary_coverage.py'],cwd='D:/SkylineVice-wt/integ',env=cleanenv)
buildenv=cleanenv.copy();buildenv.update(CARGO_TARGET_DIR=str(ROOT/'target/verification-clean'),CARGO_BUILD_JOBS='1',CMAKE_BUILD_PARALLEL_LEVEL='1',CARGO_NET_OFFLINE='true')
run('clean-build',['cargo','build','--locked','--offline','--release','-p','skylinevice-arena-host'],env=buildenv,timeout=240)
(OUT/'commands.json').write_text(json.dumps(records,indent=2),encoding='utf-8')
print('Receipts:',OUT,flush=True)
