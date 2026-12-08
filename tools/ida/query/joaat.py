"""Jenkins one-at-a-time hash (RAGE name hash, lower-cased input). usage: joaat.py <string> [...]"""
import sys
def joaat(s):
    h=0
    for c in s.lower().encode():
        h=(h+c)&0xffffffff; h=(h+(h<<10))&0xffffffff; h^=h>>6
    h=(h+(h<<3))&0xffffffff; h^=h>>11; h=(h+(h<<15))&0xffffffff
    return h
if __name__=='__main__':
    for s in sys.argv[1:]: print(f'{joaat(s):08X} {s}')
