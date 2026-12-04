import sys, struct
args=sys.argv[1:]
sys.path.insert(0, 'D:/SkylineVice/target/wk-r40-g1')
import io, contextlib
sys.argv=['x']
with contextlib.redirect_stdout(io.StringIO()):
    import ptrrefs
rel = {a: ad for a, ty, ad in ptrrefs.rela}
print(len(rel))
for base in [int(x,16) for x in args]:
    print(f'{base:08X}:', ' '.join(f'{(rel.get(base+8*i) or 0):08X}' for i in range(-2, 10)))
