"""Byte-checked allocation, CPU upload and retirement of row 181's frame records."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


from installers.symbols import pe_sym, sym
import struct

from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


_PREPARE = b"skylinevice_prepare_startup_frame_records"
_IS_NATIVE = b"skylinevice_startup_frame_records_native"
_WRITE = b"skylinevice_write_startup_frame_records"
_RETIRE = b"skylinevice_retire_startup_frame_records"
_DECLARE = b"skylinevice_declare_startup_frame_records"
EXPORTS = (_PREPARE, _IS_NATIVE, _WRITE, _RETIRE, _DECLARE)

# All anchors are PE RVAs (retail ELF address + 0x10000).
_SHELL = sym("Row181FrameRecordShell")
_PREPARE_SITE = sym("Row181FrameRecordPrepareSite")
_WRITE_SITE = sym("Row181FrameRecordWriteSite")
_RETIRE_SITE = sym("Row181FrameRecordRetireSite")
_PREPARE_CALL = "e853aba100"
_WRITE_LOAD = "488b3d52a01f0a"
_DECLARE_SITE = pe_sym("ArenaAttachAnchor1066")
_DECLARE_LOAD = "498b14c64885d2"
_DECLARE_JOIN = _DECLARE_SITE + 0x39  # 06F6A026, stock null-child JE target
_RETIRE_LOAD = "488b3b4885ff"


def install_row181_frame_records(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append allocation, upload, order-only declaration and retirement hooks."""
    for rva, original in (
        (_PREPARE_SITE, _PREPARE_CALL),
        (_PREPARE_SITE - 6, "4531c04531c9"),  # no source and no wrapper flags
        (_PREPARE_SITE + 5, "e86e150000"),
        (pe_sym("Row181FrameRecordRow181FrameRecordsAnchor5"), "4883c42084c0752a"),  # cleanup and false branch of the wrapper
        (pe_sym("Row181FrameRecordRow181FrameRecordsAnchor6"), "4883f8ff7402cd415dc3"),  # original error convention and epilogue
        (_DECLARE_SITE, _DECLARE_LOAD + "7430"),
        (_WRITE_SITE, _WRITE_LOAD),
        (_WRITE_SITE + 7, "488db550c8ffffc5f857c0"),
        (pe_sym("Row181FrameRecordRow181FrameRecordsAnchor7"), "e89320000084c07418488bbd50c8ffff488db590c8ffffba40370000e8b7b2c207"),
        (pe_sym("Row181FrameRecordRow181FrameRecordsAnchor8"), "488b0518da0a09"),
        (pe_sym("Row181FrameRecordRow181FrameRecordsAnchor9"), "554889e5415653"),  # retail slot selection
        (_RETIRE_SITE, _RETIRE_LOAD + "740c"),
        (pe_sym("Row181FrameRecordRow181FrameRecordsAnchor10"), "4889dfe8ac18ba01be400000004889dfe87f47a0f9"),
    ):
        expected = bytes.fromhex(original)
        if read_bytes(rva, len(expected)) != expected:
            raise ValueError(f"Unexpected row 181 frame record instructions at {rva:#x}")

    iats = {name: export_iat_rva(name) for name in EXPORTS}

    def install(site, original, build):
        start = scene_code_rva + len(scene_code)
        code = bytearray(_SAVE)
        labels = {}
        patches = []

        def emit(encoded):
            code.extend(bytes.fromhex(encoded))

        def relative(opcode, target):
            emit(opcode)
            patches.append((len(code), target))
            code.extend(b"\0" * 4)

        def label(name):
            labels[name] = start + len(code)

        build(code, emit, relative, label)
        label("invalid")
        code.extend(_RESTORE)
        emit("0f0b")
        for at, target in patches:
            address = labels[target] if isinstance(target, str) else target
            struct.pack_into("<i", code, at, address - start - at - 4)
        app_retarget(site, original, start, b"\xe9")
        scene_code.extend(code)

    def prepare(code, emit, relative, label):
        emit("4585c9")  # wrapper R9D must be zero
        relative("0f85", "invalid")
        # (image, shell, mode, rows, stride, source)
        emit("4d89c14189c889d189f24889fec5f877")
        relative("488d3d", 0)
        relative("ff15", iats[_PREPARE])
        emit("83f801")
        relative("0f87", "invalid")
        relative("0f82", "allocation_failed")
        code.extend(_RESTORE)
        emit("b001")  # stock wrapper's successful boolean return
        relative("e9", _PREPARE_SITE + 5)

        label("allocation_failed")
        code.extend(_RESTORE)
        relative("e8", "stock_failure_frame")
        relative("e9", _PREPARE_SITE + 5)
        label("stock_failure_frame")
        # The stock wrapper has removed its outgoing arguments at this cut.
        # Enter the original error/TLS arm with the same RBP frame and stack.
        emit("554889e531c0")
        relative("e9", sym("Row181FrameRecordPrepareSite11"))

    def write(code, emit, relative, label):
        relative("488b3d", _SHELL)
        emit("4889bc2410020000c5f877")  # retain this exact shell across calls
        relative("ff15", iats[_IS_NATIVE])
        emit("85c0")
        relative("0f84", "stock_map")
        emit("83f801")
        relative("0f85", "invalid")
        emit("488bbc2410020000")
        relative("e8", sym("Row181FrameRecordWriteSite12"))
        # (image, shell, selected slot, original tight source, size)
        emit("89c2488bb42410020000488d8d90c8ffff41b840370000")
        relative("488d3d", 0)
        relative("ff15", iats[_WRITE])
        emit("83f801")
        relative("0f87", "invalid")
        code.extend(_RESTORE)
        relative("e9", sym("Row181FrameRecordWriteSite13"))  # both stock map outcomes join here

        label("stock_map")
        code.extend(_RESTORE)
        relative("488b3d", _SHELL)
        relative("e9", _WRITE_SITE + 7)

    def declare(code, emit, relative, label):
        # 0021EC00 has already selected EAX. R14 is the exact title shell.
        emit("89c24c89f6c5f877")  # edx = eax, rsi = r14
        relative("488d3d", 0)
        relative("ff15", iats[_DECLARE])
        emit("83f801")
        relative("0f87", "invalid")
        relative("0f82", "stock_child")
        code.extend(_RESTORE)
        relative("e9", _DECLARE_JOIN)
        label("stock_child")
        code.extend(_RESTORE)
        emit(_DECLARE_LOAD)
        relative("e9", _DECLARE_SITE + 7)  # stock JE consumes test rdx,rdx

    def retire(code, emit, relative, _label):
        emit("4889dec5f877")  # shell in RBX at the stock nonnull branch
        relative("488d3d", 0)
        relative("ff15", iats[_RETIRE])
        emit("83f801")
        relative("0f87", "invalid")
        code.extend(_RESTORE)
        emit(_RETIRE_LOAD)
        relative("e9", _RETIRE_SITE + 6)  # stock child checks and shell free

    install(_PREPARE_SITE, _PREPARE_CALL, prepare)
    install(_WRITE_SITE, _WRITE_LOAD, write)
    install(_DECLARE_SITE, _DECLARE_LOAD, declare)
    install(_RETIRE_SITE, _RETIRE_LOAD, retire)
