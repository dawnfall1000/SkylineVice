import sys
args=sys.argv[1:]
sys.path.insert(0, 'D:/SkylineVice/target/wk-r40-g1')
import io, contextlib
sys.argv=['x']
with contextlib.redirect_stdout(io.StringIO()):
    import ptrrefs
rel = {a: ad for a, ty, ad in ptrrefs.rela}
base=int(args[0],16)
for s in args[1:]:
    o=int(s,16); print(f'slot {o:#x} -> {rel.get(base+o,0):08X}')
