"""Offline PE preflight and real producer fixture; no title execution."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import json, mmap, os, shutil, struct, subprocess
from pathlib import Path
from installers.sched.attach_ps5_row181_terrain_ped import install_row181_terrain_ped

ROOT=_SV_ROOT
OUT=ROOT/'target/wk-r181tp'
SRC=ROOT/'crates/skylinevice-arena-host/src'
RELEASE=ROOT/'target/arena-host/release'

def preflight(stage):
    with (ROOT/'target'/stage/'retail.exe').open('rb') as f, mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ) as pe:
        nt=struct.unpack_from('<I',pe,60)[0]; n=struct.unpack_from('<H',pe,nt+6)[0]; size=struct.unpack_from('<H',pe,nt+20)[0]
        sections=[struct.unpack_from('<III',pe,nt+24+size+40*i+12) for i in range(n)]
        def read(rva,length):
            for start,raw,off in sections:
                if start<=rva and rva+length<=start+raw:return pe[off+rva-start:off+rva-start+length]
            raise ValueError(hex(rva))
        code=bytearray(); patches=[]; base=0x18000000
        install_row181_terrain_ped(code,base,lambda _:base-8,lambda *p:patches.append(p),read)
        spans=set();manifest=[]
        for rva,old,target,op in patches:
            length=len(bytes.fromhex(old)); assert read(rva,length)==bytes.fromhex(old)
            window=set(range(rva,rva+length));assert not window & spans;spans |=window
            assert op==b'\xe9' and base<=target<base+len(code)
            manifest.append(dict(rva=hex(rva),original=old,fragment_offset=target-base))
        (OUT/(stage+'.json')).write_text(json.dumps(manifest,indent=2));(OUT/(stage+'.bin')).write_bytes(code)
        corrupt=lambda r,n:bytes(n) if r==0x5b9c0ee+0x10000 else read(r,n)
        untouched=bytearray(); pending=[]
        try:install_row181_terrain_ped(untouched,base,lambda _:base-8,lambda *p:pending.append(p),corrupt)
        except ValueError:pass
        else:raise AssertionError('late corruption accepted')
        assert not untouched and not pending
        print(stage,len(patches),'disjoint patches;',len(code),'fragment bytes; late corruption rejected',flush=True)
        return manifest,code

# The actual crate and renderer, not substitute owners. Only the scratch crate
# gains a main and the module declaration that the integrator will wire.
HARNESS=r'''
pub(crate) fn fixture(){
 let mut image=vec![0u8;SHIFT+0xc36ba50];let base=image.as_mut_ptr() as usize;
 let mut frame=[0usize;96];let bp=frame.as_mut_ptr() as usize+0x180;
 let mut parent=[0usize;4];let mut spill=[0usize;40];let sp=spill.as_mut_ptr() as usize;
 let put=|p:usize,v:usize|unsafe{(p as *mut usize).write_unaligned(v)};
 let copy=|p:usize,s:&[u8]|unsafe{std::ptr::copy_nonoverlapping(s.as_ptr(),p as *mut u8,s.len())};
 let go=|id,op|unsafe{skylinevice_row181_terrain_ped(base,id,op,bp,sp)};
 for pass in 0..2 {
 if pass==1{assert!(crate::renderer_resources::skylinevice_initialize_renderer_pool(16));}
 for id in 0..7{frame.fill(0);spill.fill(0);put(bp,parent.as_mut_ptr() as usize);parent[1]=base+SHIFT+0x699d07b;put(bp+8,base+SHIFT+match id{0|1=>0x699d07b,2=>0x643d87d,5|6=>0x643d882,_=>0x699d080});
 if id<2{let (d,s,p,c)=if id==0{(0x70,0xa0,0x74,0x60)}else{(0xb2,0x60,0xa4,0x70)};copy(bp-d,&DESC);copy(bp-p,&SEEDS[id].to_le_bytes());put(bp-s,bp-p);put(bp-s+8,4);spill[5]=bp-d;spill[7]=bp-s;spill[3]=8;spill[26]=bp-c;}else if id==2{spill[7]=bp-0xc6;spill[3]=bp-0x60;copy(bp-0xc6,&RAW);spill[26]=0x88;}else if id==5{spill[4]=0x280028;spill[5]=0x100000;spill[6]=4;spill[7]=0x2a;spill[3]=0x88;spill[2]=0xff;}else if id==6{spill[4]=8;spill[5]=4;spill[6]=1;spill[7]=0;spill[3]=0x90;spill[2]=0;spill[26]=0x27;spill[27]=0;spill[28]=0;}else{spill[4]=[0x340003,0x360003][id-3];spill[5]=COUNTS[id-3] as usize;spill[6]=4;spill[7]=0x2a;spill[3]=0x88;spill[2]=0x27;}
 let caller=word(bp+8);put(bp+8,caller+1);assert_eq!(go(id,0),0);put(bp+8,caller);
 put(base+SHIFT+CELLS[id][0],9);assert_eq!(go(id,0),0);put(base+SHIFT+CELLS[id][0],0);
 assert_eq!(go(id,0),if pass==0{3}else{1},"root {id}");assert_eq!(go(id,2),pass);
 if pass==0{continue}assert_eq!(go(id,0),2);
 if id>=2{spill[4]=0;spill[6]=0;if id==6{spill[26]=0;spill[27]=0;spill[28]=0;}if id==2{spill[5]=bp-0xa0;copy(bp-0xa0,&[2,0,0,0,0,0,0,0,15,0,0,0,0,0,0,0,255,15,0,0,0,0,0,0,0,0,0,0])}else{let d=if id>=5{bp-0x34}else{bp-0x48};spill[5]=d;copy(d,&[0,0,0,0,255,255,255,255,0,0,0,0])}assert_eq!(go(id,1),1);let held=ped_alias(base,CELLS[id][1]); if id>=3 {let b=held.as_ref().unwrap().binding();assert_ne!(b.buffer,vk::Buffer::null());assert_eq!((b.offset,b.range),(0,storage_bytes(id)));}assert_eq!(go(id,4),2);assert_eq!(go(id,3),1);assert!(ped_alias(base,CELLS[id][1]).is_none());if let Some(v)=held{assert_ne!(v.binding().buffer,vk::Buffer::null())}}
 let seed=seed_texture(base,CELLS[id][0]);assert_eq!(seed.is_some(),id<2);assert_eq!(go(id,4),1);assert_eq!(go(id,2),1);if let Some(s)=seed{assert_ne!(s.sampled_view(),vk::ImageView::null());assert!(seed_texture(base,CELLS[id][0]).is_none())}
 }}drain();for id in 0..5{assert_eq!(go(id,2),0)}println!("7 roots, 5 aliases: absent-device failure, caller/cell admission, GPU creation, duplicate refusal and ordered retirement passed");}
'''

def rust_fixture():
    work=OUT/'src';shutil.copytree(SRC,work,dirs_exist_ok=True)
    child='startup_row181_terrain_ped'
    with (work/(child+'.rs')).open('a') as f:f.write(HARNESS)
    if f'mod {child};' not in (work/'vkcore/startup_targets.rs').read_text():
        with (work/'vkcore/startup_targets.rs').open('a') as f:f.write(f'\n#[path="{child}.rs"] pub(crate) mod {child};\n')
    with (work/'lib.rs').open('a') as f:f.write(f'\nfn main(){{startup_targets::{child}::fixture()}}\n')
    fp=RELEASE/'.fingerprint'; deps=RELEASE/'deps'; exe=OUT/'terrain-ped.exe'
    candidates=sorted(fp.glob('skylinevice-arena-host-*/lib-*.json'),key=lambda p:p.stat().st_mtime,reverse=True)
    for c in candidates:
        args=[]
        for _,name,_,h in json.loads(c.read_text())['deps']:
            matches=[p for p in fp.glob('*/lib-'+name) if p.read_text()==h.to_bytes(8,'little').hex()];
            if not matches:break
            lib=deps/('lib'+name+'-'+matches[0].parent.name.rsplit('-',1)[1]+'.rlib')
            if not lib.exists():break
            args+=['--extern',f'{name}={lib}']
        else:break
    else:raise RuntimeError('no complete pinned arena dependency set')
    cmd=['rustc','--edition=2024','--crate-name','terrain_ped_fixture','-Awarnings','-C','panic=abort','-L',f'dependency={deps}',*args,str(work/'lib.rs'),'-o',str(exe)]
    for name in ['SDL3-static.lib','gdeflate.lib']:
        for path in RELEASE.glob('build/**/'+name):cmd+=['-L',f'native={path.parent}']
    env=dict(os.environ,CARGO_MANIFEST_DIR=str(SRC.parent),VK_LOADER_LAYERS_DISABLE='~implicit~')
    subprocess.run(cmd,check=True,env=env);subprocess.run([str(exe)],check=True,env=env,timeout=90)

def execute_thunks(manifest, fragment):
    """Native x64, stubbed dispatch only. The Rust fixture tests the real dispatch."""
    import ctypes as C
    from installers.sched.attach_ps5_row181_terrain_ped import CALLS, _pe
    from tests.sched.test_ps5_row189_visibility_attachment import assemble
    k=C.WinDLL('kernel32');k.VirtualAlloc.argtypes=[C.c_void_p,C.c_size_t,C.c_ulong,C.c_ulong];k.VirtualAlloc.restype=C.c_void_p
    k.VirtualFree.argtypes=[C.c_void_p,C.c_size_t,C.c_ulong];scene=0x18000000; work=scene+0x10000
    base=k.VirtualAlloc(None,work+0x4000,0x2000,0x40);assert base
    pages=set()
    def put(r,b):
        b=bytes.fromhex(b) if isinstance(b,str) else bytes(b)
        for p in range(r&-4096,(r+len(b)+4095)&-4096,4096):
            if p not in pages:assert k.VirtualAlloc(base+p,4096,4096,0x40);pages.add(p)
        C.memmove(base+r,b,len(b))
    def number(r):return C.c_uint64.from_address(base+r).value
    def code(r,*parts):put(r,assemble(r,*parts))
    data=work+0x1000;bp=data+0x800;done=work+0x600;spy=work+0x700
    try:
        put(scene,fragment);put(scene-8,struct.pack('<Q',base+spy));put(data,bytes(4096));put(_pe(0x9ab0c60),bytes.fromhex('02000000000000000f00000000000000'));put(_pe(0xc36ba48),bytes(8))
        # Save Win64 nonvolatiles affected by the harness. Establish two stock
        # stack arguments; all routes normalize RSP at `done`.
        put(done,'5f5e5b5dc3');spots={int(p['rva'],16):scene+p['fragment_offset'] for p in manifest}
        for site,h,idx,op in CALLS:
            rva=_pe(site);callee=rva+5+struct.unpack_from('<i',bytes.fromhex(h),1)[0];entry=spots[rva]
            code(work,'55535657',('488d2d',bp),'bf443322116a226a11',('e9',entry))
            code(callee,'488b0424',('488905',data+64),'488b442408',('488905',data+72),'b855000000c3')
            code(rva+5,'4883c410',('e9',done));code(_pe(0x643da92),'b877000000',('e9',done))
            for status in (0,1,3):
                put(data+64,bytes(16));code(spy,('48893d',data),('488935',data+8),('488915',data+16),('48890d',data+24),'498b4020',('488905',data+32),b'\xb8'+struct.pack('<I',status),'c3')
                result=C.CFUNCTYPE(C.c_uint64)(base+work)();assert (number(data),number(data+8),number(data+16),number(data+24),number(data+32))==(base,idx,op,base+bp,0x11223344)
                if status==0:assert (result,number(data+64),number(data+72))==(0x55,base+rva+5,0x11)
                elif status==1 and site==0x643da2a:
                    assert result==0x77 and C.string_at(base+bp-0xa0,28)==bytes.fromhex('02000000000000000f00000000000000ff0f00000000000000000000')
                else:assert result==0 and number(data+64)==0
        from installers.sched.attach_ps5_row181_terrain_ped import READS
        traps=[]; expected=[0,0]; handler_type=C.WINFUNCTYPE(C.c_long,C.POINTER(C.c_void_p))
        @handler_type
        def handler(p):
            rip=C.c_uint64.from_address(p[1]+0xf8)
            if C.c_uint32.from_address(p[0]).value!=0xc000001d or not expected[0]<=rip.value<expected[1] or C.string_at(rip.value,2)!=b'\x0f\x0b':return 0
            traps.append(rip.value);rip.value=base+done;return -1
        k.AddVectoredExceptionHandler.argtypes=[C.c_ulong,handler_type];k.AddVectoredExceptionHandler.restype=C.c_void_p;k.RemoveVectoredExceptionHandler.argtypes=[C.c_void_p]
        veh=k.AddVectoredExceptionHandler(1,handler);assert veh
        try:
            for i,sites in READS.items():
                for s in sites.split():
                    a,h=s.split(':');rva=_pe(int(a,16));original=bytes.fromhex(h);entry=spots[rva];end=min((v for v in spots.values() if v>entry),default=scene+len(fragment))
                    expected[:]=[base+entry,base+end];code(work,'55535657',('e9',entry));code(rva+len(original),'b866000000',('e9',done));put(rva+len(original)+struct.unpack_from('<i',original,3)[0],bytes(8))
                    for owner in ([0,1] if i==0 else [i]):
                        code(spy,'31c083fe'+f'{owner:02x}'+'0f94c0c3');before=len(traps);C.CFUNCTYPE(C.c_uint64)(base+work)();assert len(traps)==before+1
                    put(spy,'31c0c3');before=len(traps);assert C.CFUNCTYPE(C.c_uint64)(base+work)()==0x66 and len(traps)==before
        finally:k.RemoveVectoredExceptionHandler(veh)
        print(len(CALLS)*3,'native x64 constructor routes passed;',len(traps),'native-reader UD2 witnesses; stock reader replay passed',flush=True)
    finally:assert k.VirtualFree(base,0,0x8000)

if __name__=='__main__':
    OUT.mkdir(parents=True,exist_ok=True)
    result=preflight('ps5-boot-current');assert result==preflight('ps5-boot-native-menu-regular-ui-smh-pe')
    execute_thunks(*result)
    rust_fixture()
