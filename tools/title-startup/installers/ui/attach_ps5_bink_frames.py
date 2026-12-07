"""Retail Bink completion and immediate movie producer, ELF 1.0.

The codec and both authored vertex streams stay stock. The native draw arm
bypasses only console bind/record/credit operations. 081A8AFC is independent.
"""
import struct

from installers.symbols import sym

EXPORTS = (
    b"skylinevice_bink_register_ring",
    b"skylinevice_bink_complete",
    b"skylinevice_bink_close",
    b"skylinevice_bink_prepare_draw",
    b"skylinevice_bink_direct",
    b"skylinevice_bink_direct_context",
    b"skylinevice_bink_target",
    b"skylinevice_bink_offscreen",
    b"skylinevice_bink_fallback_clear",
    b"skylinevice_bink_native_cpu_planes",
    b"skylinevice_bink_direct_wrap",
    b"skylinevice_bink_direct_restore",
    b"skylinevice_bink_no_wrapped_target",
    b"skylinevice_bink_wrote_video",
)


def pe(name):
    return sym(name) + 0x10000


def install(scene, base, iats, tls_index, read, retarget):
    (reg, done, close, prepare, direct_draw, direct_context, target, offscreen_draw,
     offscreen_clear, cpu_planes, direct_wrap, direct_restore, no_wrapped_target, wrote_video) = iats

    def tls(out, rel):
        out('65488b042558000000')
        rel('8b0d', tls_index)
        out('488b04c8')
    def emit(site_name, original, build):
        site, at = pe(site_name), base + len(scene)
        stock = bytes.fromhex(original)
        if read(site, len(stock)) != stock:
            raise ValueError(f"Unexpected retail Bink window {site_name}")
        code = bytearray()
        def hex_(s):
            code.extend(bytes.fromhex(s))
        def rel(op, target):
            hex_(op)
            code.extend(struct.pack('<i', target - (at + len(code) + 4)))
        def call_import(iat):
            rel('ff15', iat)
        def require_result(wide=False):
            hex_('4885c075020f0b' if wide else '85c075020f0b')
        build(site, hex_, rel, call_import, require_result)
        retarget(site, original, at, b'\xe9')
        scene.extend(code)

    def registration(site, out, rel, call, check):
        # Stock call has returned, RBX is movie. Only RCX is subsequently
        # loaded from the displaced RIP-relative cookie slot.
        out('4889de')
        rel('488d3d', 0)
        call(reg)
        check()
        rel('488b0d', site + 7 + 0x09ef3087)
        rel('e9', site + 7)
    emit('RetailBinkRingRegistered', '488b0d8730ef09', registration)

    def completion(site, out, rel, call, check):
        # RSP aligned (push RBP/R14/RBX); RBX is HBINK; EAX, flags dead.
        # Do not let the stock +2E0 writer clear the in-flight bit until
        # every completed CPU row has been snapshotted.
        out('4889de')
        rel('488d3d', 0)
        call(done)
        check()
        out('8b83cc060000')
        rel('e9', site + 6)
    emit('RetailBinkFrameCompleted', '8b83cc060000', completion)

    def writer(callee):
        def wrote(site, out, rel, call, check):
            # JMP detour leaves original stack arguments in place. Mark only
            # after an actual writer call, never at the no-video D63 join.
            rel('e8', pe(callee))
            out('4883ec10488904244c89ee')  # RSI=HBINK; save writer result
            rel('488d3d', 0)
            call(wrote_video)
            check()
            out('488b04244883c410')
            rel('e9', site+5)
        return wrote
    emit('RetailBinkSliceWriterCall', 'e88c430000', writer('RetailBinkSliceWriter'))
    emit('RetailBinkAlternateSliceWriterCall', 'e8945c0100', writer('RetailBinkAlternateSliceWriter'))

    def closing(site, out, rel, call, check):
        # BinkClose entry RSP=8 mod 16. Save the original HBINK and recreate
        # the initial test/null continuation after notifying the owner.
        out('574889fe')
        rel('488d3d', 0)
        call(close)
        check()
        out('5f4885ff')
        rel('0f84', site + 9 + 0x8b)
        rel('e9', site + 9)
    emit('RetailBinkClose', '4885ff0f848b000000', closing)

    def extraction(_site, out, rel, _call, _check):
        # ExtractRetailBinkDecodedFrameRecord just returned true. Stock pack
        # takes movie in RAX, un-substituted LUT root in RCX. Replace the
        # five console plane binds, LUT bind and early console clear.
        out('4c89e8488b8d88feffff')
        rel('e9', pe('RetailBinkRejoinConstPack'))
    emit('GuardRetailBinkDecodedPlaneConsumer', '4180bd0102000001', extraction)

    def select(_site, out, rel, call, check):
        # R15 is the real bound target argument. Retain its identity without
        # altering either the UI target stack or the guest renderer context.
        out('4889c24c89fe4889d9')   # RDX=tcb, RSI=view, RCX=request
        rel('488d3d', 0)
        call(target)
        check()
        rel('e9', pe('RetailBinkOffscreenAdmission'))
    emit('RetailBinkOffscreenSelect', '4c8ba0d8ffffff', select)

    def author(_site, out, rel, call, check):
        # R15d is the stock trunc(opacity * 255) after C8D. The four XY
        # vectors are already in the producer's stack; no texture state is
        # overwritten or borrowed from TLS-0x28.
        out('4889ea4489fe')   # RDX=frame, ESI=alpha
        rel('488d3d', 0)
        call(offscreen_draw)
        check()
        rel('e9', pe('RetailBinkOffscreenCpuTail'))
    emit('RetailBinkOffscreenAuthor', '488bb8d8ffffff', author)

    def fallback_clear(_site, out, rel, call, check):
        out('4889d6')   # stock choice in RDX: transparent or opaque black
        rel('488d3d', 0)
        call(offscreen_clear)
        check()
        rel('e9', pe('RetailBinkOffscreenClearDone'))
    emit('RetailBinkOffscreenFallbackClear', 'c6872421010001', fallback_clear)

    def restore_config(site, _out, rel, _call, _check):
        # No console configuration or transient record was installed.
        rel('e9', site+5)
    emit('RetailBinkOffscreenResetConfig', 'e8380364fe', restore_config)

    def end_scope(_site, _out, rel, _call, _check):
        rel('e9', pe('RetailBinkOffscreenEpilogue'))
    emit('RetailBinkOffscreenResetFlag', '80b82c22010001', end_scope)

    def stage(_site, out, rel, call, check):
        # Stock finished packing its local 0xa0 bytes. Retain the native
        # prepared draw by caller/context; obey the real stock EBX result.
        tls(out, rel)
        out('488b88201300004c89ee4889ea')  # RCX=camera, RSI=movie, RDX=RBP
        rel('488d3d', 0)
        out('c5f877')  # vzeroupper (no live vectors at stock return)
        call(prepare)
        check()
        rel('e9', pe('RetailBinkExtractEpilogue'))
    emit('RetailBinkStageNativePass', '48833dfa8ca00100', stage)

    def direct_state(_site, out, rel, call, check):
        # RAX is the TCB after the camera activation. The preset stores
        # only affect the console context; the native pass owns those states.
        out('4889c64c89e2')   # RSI=tcb, RDX=layer record
        rel('488d3d', 0)
        call(direct_context)
        check()
        rel('e9', pe('RetailBinkDirectHdrGate'))
    emit('RetailBinkDirectState', '488b80d8ffffff', direct_state)

    def wrap(site, out, rel, call, check):
        # Preserve the wrapper's stock (target, 0x100 | old_dirty) aggregate.
        out('574889fe4889d150')  # save target and align; RSI=target, RCX=flags
        rel('488d3d', 0)
        call(direct_wrap)      # XMM0 still holds the stock B/A lanes
        check()
        out('89c2585f4889f8')  # RDX=metadata; RAX=original target
        rel('e9', site+5)
    emit('RetailBinkDirectWrappedCall', 'e8db19fdff', wrap)

    def restore(_site, out, rel, call, check):
        # The guest wrapper already restored its frame (tail call ABI).
        out('4883ec084889f24889fe')
        rel('488d3d', 0)
        call(direct_restore)
        check()
        out('4883c408c3')
    emit('RetailBinkDirectWrappedRestore', 'e94a1cfdff', restore)

    def no_target(_site, out, rel, call, check):
        # 05210A45: the wrapped arm has no target and returns without
        # drawing. Don't enter its stock console target teardown.
        rel('488d3d', 0)
        call(no_wrapped_target)
        check()
        rel('e9', pe('RetailBinkVideoReturn'))
    emit('RetailBinkNoWrappedTarget', '488b98d8ffffff', no_target)

    def direct_cache(site, out, rel, call, _check):
        # R8 is the authored LUT passed to 089E0AB0. Retain the stock CLWB
        # path for nonnative codecs; native planes were snapshotted at finish.
        out('4150514c89fe')  # save R8 (LUT), RCX; RSI=movie
        rel('488d3d', 0)
        call(cpu_planes)
        out('59415883f80275020f0b85c0')
        rel('0f85', pe('RetailBinkDirectPostCache'))
        out('4963476c488d1480')
        rel('e9', site+8)
    emit('RetailBinkDirectCache', '4963476c488d1480', direct_cache)

    def direct(_site, out, rel, call, check):
        # Stock has formed the tint and loaded XMM0 = width/height.
        out('4409f389de4889ea')  # ESI=ARGB, RDX=frame
        rel('488d3d', 0)
        call(direct_draw)  # XMM0 is the fourth SysV operand (packed u64 as f64)
        check()
        out('488b5d884c8b75b8')  # wrapper target/metadata used at 05210A8D
        rel('e9', pe('RetailBinkDirectCameraRestore'))
    emit('RetailBinkDirectAuthor', '4c8bb8d8ffffff', direct)

    def rejected_direct(_site, _out, rel, _call, _check):
        # Nothing was bound by 089E0AB0 on its false path. The rest of the
        # tail only restores the legacy draw state skipped above.
        rel('e9', pe('RetailBinkDirectCameraRestore'))
    emit('RetailBinkDirectRejected', '48833d32871d05007405e86beadefa', rejected_direct)
