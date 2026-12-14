"""Extract the PPSA38500 1.002 package to an app0 folder with sv-pkgfs.

Files listed in LINK are not copied when the 1.0 dump on F: holds a byte-identical copy
(checked on sampled ranges); they become symlinks instead (G: lacks room for all 580 GB).
"""
import concurrent.futures as cf, hashlib, os, subprocess, sys, time

PKG = r'G:/PS5DumpV1-002/EP1004-PPSA38500_00-GRANDTHEFTAUTO00-A0102-V0102.pkg'
TOOL = r'D:/SkylineVice/target/wk-r57/release/pkgfs.exe'
OUT = r'G:/gta6-app0'
OLD = r'F:/GTAVIPS5'
LINK = {'levels_concat.rpf', 'pack/core_bvh8/core_bvh8_concat.rpf'}
SAMPLES = 24
CHUNK = 1 << 20


def read(path, off, n):
    return subprocess.run([TOOL, 'read', PKG, path, str(off), str(n)], capture_output=True, check=True).stdout


def same_as_old(path, size):
    old = os.path.join(OLD, path)
    if not os.path.isfile(old) or os.path.getsize(old) != size:
        return False
    with open(old, 'rb') as f:
        for i in range(SAMPLES):
            off = (size - CHUNK) * i // (SAMPLES - 1)
            f.seek(off)
            if f.read(CHUNK) != read(path, off, CHUNK):
                return False
    return True


def extract(path, size):
    dst = os.path.join(OUT, path)
    if os.path.exists(dst) and os.path.getsize(dst) == size:
        return f'skip {path}'
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    tmp = dst + '.part'
    with open(tmp, 'wb') as f:
        r = subprocess.run([TOOL, 'read', PKG, path], stdout=f, stderr=subprocess.PIPE, text=True)
    if r.returncode:
        os.remove(tmp)
        if 'encrypted' in r.stderr and path.startswith('sce_sys/'):
            return f'encrypted, not extracted: {path}'
        raise RuntimeError(f'{path}: {r.stderr.strip()}')
    if os.path.getsize(tmp) != size:
        raise RuntimeError(f'{path}: size {os.path.getsize(tmp)} != {size}')
    os.replace(tmp, dst)
    return f'ok {path} {size/1e9:.2f} GB'


def main():
    rows = subprocess.run([TOOL, 'tree', PKG], capture_output=True, text=True, check=True).stdout.splitlines()
    files = []
    for r in rows:
        size, attr, mode, path = r.split('\t')
        if path and not mode.startswith('4'):
            files.append((path, int(size)))
    os.makedirs(OUT, exist_ok=True)
    for path, size in files:
        if path in LINK:
            dst = os.path.join(OUT, path)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            if not os.path.lexists(dst):
                if not same_as_old(path, size):
                    sys.exit(f'{path}: differs from {OLD}; extract it elsewhere')
                os.symlink(os.path.join(OLD, path), dst)
            print('link', path, flush=True)
    work = sorted((f for f in files if f[0] not in LINK), key=lambda f: -f[1])
    t0 = time.time()
    with cf.ThreadPoolExecutor(6) as ex:
        for msg in ex.map(lambda f: extract(*f), work):
            print(f'{time.time()-t0:7.0f}s {msg}', flush=True)
    print('done', len(work), 'files')


if __name__ == '__main__':
    main()
