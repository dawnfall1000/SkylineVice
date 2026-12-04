"""Test-run guard: any subprocess that is not python/py/git/tar/llvm-readobj/llvm-objdump raises PARENT_ONLY (no cargo, rustc, ffmpeg, GPU programs, title). Loaded through PYTHONPATH by run_gpu_free.py."""
import subprocess, os, sys
_ok = {'python3.12','python3.12.exe','py', 'py.exe', 'git', 'git.exe', 'tar', 'tar.exe', 'llvm-readobj', 'llvm-readobj.exe', 'python', 'python.exe', 'llvm-objdump', 'llvm-objdump.exe'}
class ParentOnly(RuntimeError): pass
def _chk(args):
    a = args if isinstance(args, (list, tuple)) else str(args).split()
    if not a: return
    exe = os.path.basename(str(a[0])).lower()
    if str(a[0])==sys.executable or exe in _ok: return
    raise ParentOnly('PARENT_ONLY blocked subprocess: ' + ' '.join(map(str, a))[:120])
_P = subprocess.Popen.__init__
def init(self, args, *k, **kw):
    _chk(args); _P(self, args, *k, **kw)
subprocess.Popen.__init__ = init
