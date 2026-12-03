import json,sys,shutil
sys.path.insert(0,'.')
from elf import rd
E=[
(0x064B05E0,'RetailHdrSettingsListener','Static app-settings delegate callback (old=rdi,new=rsi): compares S+0x44C gamma, +0x430 hdrIntensity, +0x440 hdrPeakBrightness, +0x444 hdrBlackLevels; publishes via 062C5160/062C4E70. Registered at 064B1A24.'),
(0x064B0F40,'RetailRendererColdInit','Comment only (existing name may differ): appends the HDR listener delegate (static object near 0x0C10E5F8) through app vtable+0xE0 at 064B1A24 when its slot is empty.'),
(0x062C5160,'PublishRetailHdrIntensityPeak','CPU-only: stores intensity, derives a float through 062C4E70, tail-jumps 04044940.'),
(0x062C4E70,'ComputeRetailHdrNitsCurve','CPU-only curve (ecx<=0x31 branch). Inference from arithmetic only.'),
(0x02BAE2D0,'AddAppSettingsListener','App vtable 0x0A3D8378 slot +0xE0 (DT_RELA addend verified). Links node into app+0x22B8 list and immediately invokes it with app+0x808.'),
(0x02BADF30,'NotifyAppSettingsListeners','Called at 03F73CF2 with (app+0x22B8, old snapshot, app+0x808). Static delegates callback(old,new); member delegates callback(this,old,new).'),
(0x02BAE3D0,'RetailAiMotionLevelListener','Static listener: mov eax,[rsi+0x644]; store 0x0A9BA544. Registered at 074343FE in 07434170.'),
(0x00F2B4D1,'RetailAiMotionLevelConsumer','Instruction site: reads 0x0A9BA544 then lea edx,[rax-2]; cmp edx,2; jae 00F2BADE.'),
(0x0386E7D0,'CreateRetailSubsurfaceRenderTargets','Reads collection+0x74 (subsurfaceScatterQuality) then creates RTs via 0386A690 (0x550046/0x550051); sole caller 02997845.'),
(0x0386D2A0,'BuildRetailWaterConfigFromSettings','Reads collection +0x19C/+0x1A0/+0x198/+0x1B0/+0x1B8 into a water config struct; callers 0386D503/0386DB81/0386DC3D/0650CBF4.'),
(0x03F73C52,'RetailApplySnapshotGroupsForNotify','Instruction range 03F73C52..03F73CB7: copies ai/audio/population groups into the old-state snapshot before the 03F73CE0 copy and 03F73CF2 notify.'),
]
ents=[{'elf_va':f'0x{va:08X}','pe_rva':f'0x{va+0x10000:08X}','name':n,'expected_elf_head_hex':rd(va,8).hex(),'action':'propose_name_preserve_existing_meaningful_name','evidence':ev,'limit':'Static original-ELF disassembly only; no IDA database opened, no title run.'} for va,n,ev in E]
q={'database':'_decomp/ps5-retail/retail.i64','elf':'_decomp/ps5-retail/eboot.elf','elf_sha256':'8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a','mapping':'PE RVA = ELF VA + 0x10000','applied':False,'entries':ents}
json.dump(q,open('D:/SkylineVice/target/ida-queue-knobs-52.json','w'),indent=2)
shutil.copyfile('D:/SkylineVice/target/ida-queue-knobs-52.json','D:/SkylineVice-wt/knobs-52/target/ida-queue-knobs-52.json')
for e in ents: print(e['elf_va'],e['name'],e['expected_elf_head_hex'])
