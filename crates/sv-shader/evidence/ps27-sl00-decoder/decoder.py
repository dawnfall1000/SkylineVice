"""Bounded sl00 structural decoder. Tags/types are numeric, NOT semantic names."""
from hashlib import sha256
import struct

def require(ok,message):
    if not ok: raise ValueError(message)

def span(data,a,b):
    require(0<=a<=b<=len(data),'span out of input')
    return {'range':[hex(a),hex(b)],'bytes':b-a,'sha256':sha256(memoryview(data)[a:b]).hexdigest()}

def tokens(data,a,b,max_tokens=65536):
    """Base-128 unsigned numeric hypothesis; accept producer's padded encodings."""
    out=[]
    while a<b:
        start=a;value=0
        for i in range(10):
            require(a<b,'unterminated base128 token')
            x=data[a];a+=1
            require(i<9 or x<2,'base128 token exceeds u64')
            value|=(x&127)<<(7*i)
            if not x&128: break
        else: raise ValueError('oversized base128 token')
        out.append({'range':[hex(start),hex(a)],'value':value})
        require(len(out)<=max_tokens,'token count cap')
    return out

def decode(data,m,f,h):
    """Derive root/schema boundaries, verify redundant target/type/revision.

    This is an empirically recovered structure, not an authoritative reader.
    No PC, liveness, source or IR interpretation is assigned.
    """
    require(m+16<=f and data[m:m+4]==b'sl00','not declared sl00')
    root,size,reserved=struct.unpack_from('<III',data,m+4)
    require(16<=root<size<=f-m and size<=4*1024*1024,'sl00 bounds')
    require(((size+15)&~15)==f-m and not any(data[m+size:f]),'sl00 padding')
    ts=tokens(data,m+root,m+size)
    target=struct.unpack_from('<I',data,h+0x4c)[0];stage=data[h+0x5a]
    revision=struct.unpack_from('<I',data,f+0x24)[0]
    # Header joins, not blind numeric target searching over arbitrary bytes.
    matches=[i for i in range(len(ts)-7) if ts[i]['value']==target and
             ts[i+1]['value'] in (11000,12000,13000) and ts[i+3]['value']==stage]
    require(len(matches)==1,'ambiguous or unsupported root schema')
    i=matches[0]
    suffix_start=len(ts)-1
    for n in (3,5):
        if len(ts)>=n and ts[-n]['value']==revision:
            suffix_start=len(ts)-n;break
    require(ts[suffix_start]['value']==revision,'root/footer revision mismatch')
    extent_index=i+4
    if stage==8:
        require([t['value'] for t in ts[i+4:i+12]]==[4,104,16,64,0,0,5,0],
                'unsupported stage8 numeric root extension')
        extent_index=i+12
    require(extent_index+2<=suffix_start,'root extents overlap revision suffix')
    a,b=ts[extent_index]['value'],ts[extent_index+1]['value']
    require(16<=a<=a+b<=root,'root section extents')
    schemas=[];p=m+16;end=m+a
    while p<end:
        start=p; tag=tokens_one(data,p,end);p=tag[1]
        fields=[]
        while True:
            require(p+2<=end,'schema field pair truncated')
            attr,form=data[p],data[p+1];p+=2
            if not attr and not form:break
            require(attr and form,'one-sided schema terminator')
            fields.append([attr,form])
            require(len(fields)<=1024,'schema field cap')
        schemas.append({'range':[hex(start),hex(p)],'tag':tag[0],'fields':fields})
        require(len(schemas)<=4096,'schema count cap')
    require(p==end,'schema table endpoint')
    return {'record':span(data,m,m+size),'root_offset_word':root,'reserved_0x0c':reserved,
            'schema_table':span(data,m+16,m+a),'schemas':schemas,
            'packed_candidate':span(data,m+a,m+a+b),'opaque_middle':span(data,m+a+b,m+root),
            'root':span(data,m+root,m+size),'root_tokens':ts,'root_header_join_index':i,
            'root_prefix_tokens':ts[:i],'root_after_extent_tokens':ts[extent_index+2:suffix_start],
            'root_stage8_extension_tokens':ts[i+4:extent_index],
            'root_revision_suffix_tokens':ts[suffix_start:],
            'correlated':{'target':target,'stage_type':stage,'revision_word':hex(revision),
                          'unassigned_family_number':ts[i+1]['value'],'unassigned_build_number':ts[i+2]['value'],
                          'table_end_relative':a,'packed_candidate_bytes':b},
            'semantics':'structural_grammar_hypothesis_only_no_shader_acceptance'}

def tokens_one(data,p,end):
    v=0
    for i in range(10):
        require(p<end,'schema token truncated')
        x=data[p];p+=1
        require(i<9 or x<2,'schema token overflow')
        v|=(x&127)<<(i*7)
        if not x&128:return v,p
    raise ValueError('schema token too long')
