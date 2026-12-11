"""Assemble metadata-only fact ledger from completed local receipts."""
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
GXDK = 'D:/SkylineVice/_SDK/Xbox-DEV-2026-10-Microsoft-GDKX-10.0.26100.9661/Extracted/2026.10-GDKX-ExtractedforBuildSystems/Microsoft GDK/261000/GXDK/'


def main():
    inventory = json.loads((HERE / 'inventory.json').read_text(encoding='utf-8'))
    receipt = json.loads((HERE / 'binary/static-receipt.json').read_text(encoding='utf-8'))
    hashes = {x['path']: x['sha256'] for x in receipt['tools']}
    xb = GXDK + 'bin/Scarlett/xbsc_xs.dll'
    nb = GXDK + 'gameKit/symbols/Scarlett/newbe_xs.dll'

    def ev(source, span):
        path = HERE / source
        sha = hashes[source] if source in hashes else hashlib.sha256(path.read_bytes()).hexdigest()
        return dict(source=source, sha256=sha, span=span)

    def fact(id, claim, status, ps5, *evidence):
        return dict(id=id, claim=claim, status=status, evidence=list(evidence), applies_to_ps5=ps5)

    def baseline_ev(name, span):
        source = '7e9e7b931de5099160537e1f0b61fc58fedc67d0:crates/sv-shader/evidence/ps27-derivative/' + name
        return dict(source=source, sha256=inventory['baseline_blobs'][source]['sha256'], span=span)

    facts = [
        fact('LOCAL-INVENTORY-BOUND', 'Seven authorized roots inventoried by filesystem/extension metadata with 200000-file per-root bound, .git/node_modules and reparse descendants excluded; all walks completed without errors. No identifiable PS5-target compiler/driver binary candidate was found. This is not a full content or archive-member search and not proof no PS5 tool exists anywhere.', 'proved', False, ev('inventory.json', '/roots and /artifacts')),
        fact('XBSC-A0-IDENTITY', 'Local Scarlett SP3 GFX10_A and GFX10 tables explicitly define split opcode A0 as image_sample_a. It is not plain opcode20 after truncating the high bit.', 'proved', False, ev(xb, 'RVA D8EB6..D8EE5 split decoder; table records 6F9600..6F966F and A67740..A677AF'), ev('binary/static-receipt.json', '/opcode_records and /code_spans/xbsc_opcode_decode')),
        fact('XBSC-A0-GRADADJUST', 'A0 adds OPF_GRADADJUST, not OPF_DERIV. GFX10_A flag index0x3F / row[0x24].bit0; GFX10 flag index0x3C / row[0x23].bit5. SAMPLE_D instead sets the explicit derivative count flag.', 'proved', False, ev(xb, 'OPF labels 0x3A6610 and 0x7159C8; A0/SAMPLE/SAMPLE_D rows 0x6F9600/6F70D0/6F71B0 and A67740/A65210/A652F0'), ev('binary/README.md', 'Opcode, operand layout and count; flag metadata')),
        fact('XBSC-A0-ADDRESS-SPAN', 'The traced GFX10_A/GFX10 disassembler count path gives A0 exactly the ordinary SAMPLE address span: 2D NSA0 A16=0 consumes two contiguous address VGPRs, A16=1 one packed VGPR. Operand rows name vdata,vaddr,srsrc,ssamp; no extra per-pixel scale or explicit derivative operands in this tool path. This is an Xbox encoding/count contract, not Sony hardware semantics.', 'proved', False, ev(xb, 'operand rows 0x486110/0x486220/0x486330 and 0x7F4B80/0x7F4C90/0x7F4DA0; count code D72B0..D749A and C4FF0..C51DF'), ev('binary/static-receipt.json', '/operand_rows and /code_spans/xbsc_mimg_acnt and /code_spans/xbsc_mimg_acnt_gfx10')),
        fact('NEWBE-SAMPLER-ENABLE-PRODUCER', 'BuildSetSamplerGradientMatrix requires four-vector sampler, sets descriptor dword2 bit31 to 1, replaces dword3 with supplied deriv_adjust value. That builder does not clear the bit and is not evidence of a disabled GPU execution branch.', 'proved', False, ev(nb, 'RVA BA3190..BA3366; bit31 constant BA3274..BA329F; lane2 reinsertion BA32DB; lane3 BA3322; helper BA5C34..BA5D44'), ev('binary/static-receipt.json', '/code_spans/newbe_sampler_builder and /code_spans/newbe_bitfield_helper')),
        fact('COMPILER-CLI-TARGET-BOUND', 'DXC raw disassembly delegates to XBSC_DisassembleRawShader; options target 2 selects GFX10_A. NewBE selects amdgcn-amd-xbox-gfx10. No PS5 target or standalone trusted PS5 CLI was established, so no found compiler/disassembler was executed.', 'proved', False, ev('binary/README.md', 'Identity and chain of evidence, DXC delegation/target selector/NewBE target triple'), ev(xb, 'export 0xA4C0 to disassembleWithSp3 A8430; target selector 0xA86E0; target string 0x3273C8')),
        fact('PS27-IMMUTABLE-ANCHOR', 'The supplied immutable prior audit identifies actual PS27 key 734c34ed9656097d, sample 0x1D0 split A0, A16=0 D16=0 NSA=0. Prior code/header SHA pins retained. This task does not re-extract the payload or re-run the one-mip proof.', 'proved', True, baseline_ev('primary-xml-audit.json', '/actual_stage'), baseline_ev('provenance.json', '/stages: PS27 header_sha256'), baseline_ev('README.md', 'Actual PS27 sampler at 0x1d0; s12..15 literal')),
        fact('PS5-XBOX-ISA-BRIDGE', 'PS5 A0 may have the same address span/flags as the recovered Scarlett opcode; comparison hypothesis only, not proved by an authorized Sony compiler or driver.', 'inferred', True, ev('binary/README.md', 'PS27 scope and remaining gap')),
        fact('PS5-A0-FULL-CONTRACT', 'Exact PS5 address layout, quad lane partners/order, inactive never-written operand consumption and disabled-adjust/nonfinite result/LOD contract remain unproved. No zero-seeding, fixed LOD, recomputing parked operands or blanket refusal relaxation is justified.', 'unknown', True, ev('binary/README.md', 'PS27 scope and remaining gap'), ev('inventory.json','/roots; negative authorized-candidate search boundary')),
    ]
    tools = []
    for t in receipt['tools']:
        name = t['path'].split('/')[-1]
        rel = t['path'].removeprefix(GXDK)
        cap = ('Symbol/build pairing only' if rel.endswith('.pdb') else
               'Scarlett SP3 disassembly/operand-span metadata, directly inspected' if rel == 'bin/Scarlett/xbsc_xs.dll' else
               'Scarlett LLVM sampler descriptor producer, directly inspected' if rel == 'gameKit/symbols/Scarlett/newbe_xs.dll' else
               'Companion build identity only; do not inherit another package binary capability' if name in {'xbsc_xs.dll','newbe_xs.dll'} else
               'Scarlett DXC frontend/disassembly delegate')
        tools.append(dict(path=t['path'],sha256=t['sha256'],capability=cap,execution_performed=False))
    for t in receipt['analysis_tools']:
        tools.append(dict(path=t['path'],sha256=t['sha256'],capability='Trusted offline analysis utility; version query and static artifact inspection, not target execution',execution_performed=True))
    result = dict(schema_version=1, shader_acceptance=False, task='t_94f020a2',
        disposition='Completed local-toolchain evidence and reproducible static capability, not a closed PS5 instruction contract',
        facts=facts,tools=tools, baseline_blobs=inventory['baseline_blobs'],
        actual_stage=dict(key='734c34ed9656097d',code_sha256='ee7d61823a0780a126fb44f085dac11a54ab73cd3a8ffdfe5c8eb3c2e667a34c',header_sha256='99db6f837a0d06090917e056fc63981c9d6ec538eb2fbeaeb9cd741bfa167d36',sample_pc='0x1d0',sampler=[0x92,0xfff000,0x06500000,0]),
        remaining_gaps=[
            dict(id='PS5-A0-AUTHORITY-BRIDGE', required='Authorized PS5-target decoder/compiler/driver evidence connecting actual A0 opcode to address span and descriptor fields. Xbox table is not this bridge.'),
            dict(id='PS27-PARTIAL-EXEC-LANE-PAIRING', required='Exact PS5 implicit derivative pair endpoints and inactive never-written source consumption; preserve defined retired-lane register snapshots.'),
            dict(id='PS27-A-DISABLED-UNDEFINED-GRADIENT',required='PS5 hardware/authoritative instruction contract for disabled-adjust, NaN/Inf/uninitialized neighbor operands and filtering/LOD; compiler sampler setter is not execution semantics.'),
            dict(id='ENABLE-MATRIX-PACKING',required='Exact PS5 matrix packing/scale and enable/disable branch. NewBE witnesses only setting the enable and opaque matrix value.')],
        commands=['py -3.12 -B crates/sv-shader/evidence/ps27-local-toolchain/inventory.py',
                  'python -B crates/sv-shader/evidence/ps27-local-toolchain/binary/recover.py',
                  'py -3.12 -B crates/sv-shader/evidence/ps27-local-toolchain/make_contract.py'],
        replay_scope=dict(independently_replayed=['12 whole-artifact hashes','6 opcode records','6 operand rows','5 focused code windows'], specialist_report_only=['OPF name pointer interpretation','DXC delegation chain','target selector and triple','GFX10 separate split-decode branch'], applies_to_ps5_meaning='Claim concerns PS5, not a proof/admission flag; status=inferred/unknown remains non-authoritative'),
        execution=dict(target_compiler=False,tests=False,gpu=False,window=False,title=False,build=False,network=False),
        followup_disposition='No additional implementation capability identified: offline static tooling exists and has been exercised. Missing PS5 authority is not created by fabricating another Xbox/PC measurement or repeating source-range search. Parent composes independent sibling evidence and decides next exact prerequisite; this evidence does not release shader acceptance.')
    with (HERE/'contract.json').open('w',encoding='utf-8',newline='\n') as f:
        f.write(json.dumps(result,indent=2)+'\n')
    print(json.dumps(dict(facts=len(facts),tools=len(tools),shader_acceptance=False),indent=2))


if __name__ == '__main__':
    main()
