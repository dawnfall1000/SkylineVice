"""Classify exact marker positions in positive stored containers; no unpacking."""
import pathlib,json,zipfile,struct,mmap,hashlib
HERE=pathlib.Path(__file__).resolve().parent
raw=json.loads((HERE/'content-receipt.json').read_text())
rows=[]
for artifact in raw['positives']:
 p=pathlib.Path(artifact['path']);hits=[int(o,16) for hit in artifact['hits'].values() for o in hit['first_offsets']]
 with p.open('rb') as source:
  digest=hashlib.sha256()
  for chunk in iter(lambda:source.read(8*1024*1024),b''):digest.update(chunk)
 if digest.hexdigest()!=artifact['sha256']:raise ValueError('positive artifact hash changed')
 if any(v['count']!=len(v['first_offsets']) for v in artifact['hits'].values()):raise ValueError('truncated positive offsets')
 row={'path':str(p),'sha256':artifact['sha256'],'matches':[]}
 if p.suffix.lower()=='.zip':
  with zipfile.ZipFile(p) as z,p.open('rb') as f:
   for e in z.infolist():
    f.seek(e.header_offset);h=f.read(30)
    if len(h)!=30:raise ValueError('short local zip header')
    n,x=struct.unpack_from('<HH',h,26);a=e.header_offset+30+n+x;b=a+e.compress_size
    for pos in hits:
     if a<=pos<b:row['matches'].append({'offset':hex(pos),'carrier':'zip_member_compressed_payload','member':e.filename,'method':e.compress_type,'compressed_size':e.compress_size,'uncompressed_size':e.file_size,'compressed_range':[hex(a),hex(b)],'reader_xref':'not_established_marker_in_compressed_data'})
 elif p.suffix.lower()=='.cab':
  with p.open('rb') as f,mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ) as d:
   if d[:4]!=b'MSCF':raise ValueError('CAB stamp')
   nf,_,flags=struct.unpack_from('<HHH',d,26);at=36;folder_reserve=data_reserve=0
   if flags&4:
    header_reserve,folder_reserve,data_reserve=struct.unpack_from('<HBB',d,at);at+=4+header_reserve
   if flags&3:raise ValueError('multi-cab strings unsupported')
   for i in range(nf):
    start,n,codec=struct.unpack_from('<IHH',d,at);at+=8+folder_reserve;q=start
    for j in range(n):
     _,size,unpacked=struct.unpack_from('<IHH',d,q);a=q+8+data_reserve;b=a+size
     if b>len(d):raise ValueError('CAB CFDATA bounds')
     for pos in hits:
      if a<=pos<b:row['matches'].append({'offset':hex(pos),'carrier':'cab_cfdata_payload','folder':i,'block':j,'codec':codec,'compressed_range':[hex(a),hex(b)],'block_uncompressed_bytes':unpacked,'reader_xref':'not_established_marker_in_compressed_data'})
     q=b
 else:raise ValueError('unexpected loose positive: inspect actual reader xrefs')
 if len(row['matches'])!=len(hits):raise ValueError('not all positive markers assigned to container payload')
 rows.append(row)
result={'scope':'all positives from exact stored-content census; archive metadata only, payloads not decompressed','loose_binary_reader_positives':0,'classifications':rows}
(HERE/'positive-classification.json').write_bytes((json.dumps(result,indent=2,sort_keys=True)+'\n').encode())
print(json.dumps({'artifacts':len(rows),'assigned_markers':sum(len(r['matches']) for r in rows),'loose_binary_reader_positives':0}))
