"use strict";

// WinDbg/CDB JavaScript collector for the pinned scene pass-11 stage.
// The normal CDB script already captures the mounted FXDB control.
const worldPath = /^\/app0\/(?:levels(?:_concat)?\.rpf|navmeshes(?:_concat)?\.rpf|textures_concat\.rpf|pack\/core_bvh8\/core_bvh8_concat\.rpf|data\/ttdb\/maps\/ttdb_maps_0_[0-7]\.ttpf)$/;
const aprFiles = new Map();
const descriptors = new Map();
const resolving = new Map();
const opening = new Map();
let request;
let retailBase;
let probeErrorReported = false;
const events = new Map();

function log(event, fields) {
    host.diagnostics.debugLog("WORLD_" + event + " " + JSON.stringify(fields) + "\n");
}

function read(address, bytes) {
    if (address.compareTo(0) !== 0) {
        try {
            return host.memory.readMemoryValues(address, 1, bytes, false)[0];
        } catch (_) {
            // The producer or provider owns invalid-pointer handling.
        }
    }
    throw new RangeError("unreadable target memory");
}

function pathAt(address) {
    let path = "";
    for (let index = 0; index < 128; index++) {
        const byte = read(address.add(index), 1);
        if (byte === 0) return path;
        if (byte < 0x20 || byte > 0x7e) return null;
        path += String.fromCharCode(byte);
    }
    return null;
}

function same(left, right) {
    return left.compareTo(right) === 0;
}

function hex(value) {
    return "0x" + value.toString(16);
}

function low32(value) {
    return (typeof value === "number" ? value : value.getLowPart()) >>> 0;
}

function remember(map, key, value) {
    if (map.size < 32 || map.has(key)) map.set(key, value);
}

function resolveStart(r, thread, each) {
    const prefix = pathAt(r.rdi);
    if (prefix === null) return;
    const matches = [];
    for (let index = 0; index < Math.min(low32(r.rdx), 256); index++) {
        try {
            const tail = pathAt(read(r.rsi.add(index * 8), 8));
            if (tail !== null && worldPath.test(prefix + tail)) {
                matches.push({ path: prefix + tail, index });
            }
        } catch (error) {
            if (!(error instanceof RangeError)) throw error;
        }
    }
    if (matches.length) {
        remember(resolving, thread, {
            each, matches, sp: r.rsp, ids: r.rcx, sizes: r.r8, results: r.r9
        });
    }
}

function resolveEnd(r, thread, each) {
    const call = resolving.get(thread);
    if (!call || call.each !== each || !same(call.sp, r.rsp)) return;
    resolving.delete(thread);
    const result = low32(r.rax) | 0;
    if (each ? result < 0 : result !== 0) return;
    for (const match of call.matches) {
        const id = read(call.ids.add(match.index * 4), 4);
        const status = each && !same(call.results, 0) ? read(call.results.add(match.index * 4), 4) : null;
        if (id !== 0xffffffff && (status === null || status === 0)) {
            remember(aprFiles, id, {
                path: match.path, size: read(call.sizes.add(match.index * 8), 8),
                resolver: each ? "ForEach" : "All", index: match.index, status
            });
        }
    }
}

function begin(route, file, id, offset, length, destination, producer, extra) {
    request = { route, id, offset, length, destination, ...extra };
    log("REQUEST", {
        route, backingPath: file.path, fileId: hex(id), producerElf: hex(producer),
        offset: hex(offset), length: hex(length), destination: hex(destination),
        backingSize: file.size === undefined ? null : hex(file.size),
        priority: extra.priority, resolver: file.resolver, resolverIndex: file.index,
        resolverStatus: file.status, producerCaller: extra.caller,
        fileObject: extra.fileObject, lane: extra.lane, finalDestination: extra.finalDestination
    });
    log("CANDIDATES", {
        mountedMember: "unresolved", codec: "unresolved", consumer: "unresolved"
    });
}

function observe(event, elf) {
    const thread = host.currentThread.Id.toString();
    const r = host.currentThread.Registers.User;
    if (event === "resolveAll" || event === "resolveEach") {
        if (!request) resolveStart(r, thread, event === "resolveEach");
    } else if (event === "resolvedAll" || event === "resolvedEach") {
        if (!request) resolveEnd(r, thread, event === "resolvedEach");
    } else if (event === "open") {
        if (request) return;
        const path = pathAt(r.rdi);
        if (path !== null && worldPath.test(path)) {
            remember(opening, thread, { path, sp: r.rsp, elf });
        }
    } else if (event === "opened") {
        if (request) return;
        const call = opening.get(thread);
        if (!call || call.elf + 5 !== elf || !same(call.sp, r.rsp)) return;
        opening.delete(thread);
        const fd = low32(r.rax);
        if ((fd | 0) >= 0) remember(descriptors, fd, { path: call.path });
    } else if (event === "close") {
        if (!request) descriptors.delete(low32(r.rdi));
    } else if (event === "positioned") {
        if (request) return;
        const fd = low32(r.rsi);
        const file = descriptors.get(fd);
        if (file) {
            begin("pread", file, fd, r.rdx, host.parseInt64(String(low32(r.r8) | 0)),
                r.rcx, elf, { priority: null, caller: hex(read(r.rsp, 8)), thread, sp: r.rsp });
        }
    } else if (event === "preadReturn") {
        if (!request || request.route !== "pread" || request.done ||
            request.thread !== thread || !same(request.sp, r.rsp)) return;
        request.done = true;
        log("COMPLETION", {
            route: request.route, result: hex(r.rax), requested: hex(request.length),
            status: (r.rax.getHighPart() & 0x80000000) !== 0 ? "failure" :
                same(r.rax, request.length) ? "success" :
                    r.rax.compareTo(request.length) < 0 ? "short" : "unexpected-count"
        });
    } else if (event === "batch") {
        if (request) return;
        const vtable = elf === 0x08415300 ? r.rax : r.r10;
        if (!same(read(vtable.add(0x228), 8), retailBase.add(0x0840a4f0))) return;
        const id = read(r.rdx, 4);
        const file = aprFiles.get(id);
        if (file) {
            begin("apr-batch", file, id, r.rcx, read(r.rsp, 8), r.r8.add(r.r9), elf, {
                priority: read(r.rsi.add(0x68), 4), fileObject: hex(r.rdx),
                lane: hex(r.rsi), command: r.rsi.add(0x28)
            });
        }
    } else if (event === "oneShot") {
        if (request) return;
        const id = low32(r.rsi);
        const file = aprFiles.get(id);
        if (file) {
            begin("apr-one-shot", file, id, r.r8, r.rcx, r.rdx, elf, {
                priority: 1, caller: hex(read(r.rbp.add(8), 8)), command: r.rdi,
                finalDestination: hex(r.r14)
            });
        }
    } else if (event === "submit") {
        if (!request || !request.command || request.submit || !same(request.command, r.rdi)) return;
        request.submit = { thread, sp: r.rsp, elf };
        log("APR_SUBMIT", { priority: low32(r.rsi), command: hex(r.rdi) });
    } else if (event === "submitted") {
        const submit = request && request.submit;
        if (!submit || submit.reported || submit.thread !== thread ||
            submit.elf + 5 !== elf || !same(submit.sp, r.rsp)) return;
        submit.reported = true;
        log("APR_SUBMIT_RESULT", { status: hex(low32(r.rax)) });
    } else if (event === "aprRead") {
        if (!request || !request.submit || request.provider) return;
        const command = r.rcx;
        if (read(command.add(8), 4) !== request.id ||
            !same(read(command.add(0x10), 8), request.destination) ||
            !same(read(command.add(0x18), 8), request.length) ||
            !same(read(command.add(0x20), 8), request.offset)) return;
        request.provider = { thread, sp: r.rsp };
    } else if (event === "aprReturn") {
        const provider = request && request.provider;
        if (!provider || request.done || provider.thread !== thread || !same(provider.sp, r.rsp)) return;
        request.done = true;
        const status = low32(r.rax);
        log("COMPLETION", {
            route: request.route, providerStatus: hex(status),
            status: status === 0 ? "success-or-EOF-zero-fill" : "failure",
            requested: hex(request.length), returnedBytes: null
        });
    }
}

// /w evaluates this while stopped at the instruction. Always leave the
// decision to stop or resume to the normal debugger breakpoints.
function worldProbe(address) {
    try {
        const key = low32(address);
        observe(events.get(key), key);
    } catch (error) {
        if (!(error instanceof RangeError) && !probeErrorReported) {
            probeErrorReported = true;
            log("PROBE_ERROR", { message: String(error) });
        }
    }
    return false;
}

function installWorldProbe() {
    if (retailBase !== undefined) throw new Error("Load the probe once per debug session");
    for (const module of host.currentProcess.Modules) {
        if (/(?:^|[\\/])retail(?:\.exe)?$/i.test(module.Name)) {
            retailBase = module.BaseAddress;
            break;
        }
    }
    if (retailBase === undefined) throw new Error("Pass-11 retail.exe is not mapped");
    const sites = [
        ["resolveAll", 0x043877eb], ["resolvedAll", 0x043877f0],
        ["resolveEach", 0x0438782b], ["resolvedEach", 0x04387830],
        ["open", 0x083fcf0c], ["opened", 0x083fcf11],
        ["open", 0x083fcf79], ["opened", 0x083fcf7e],
        ["close", 0x08f667d0], ["positioned", 0x083fd050],
        ["batch", 0x08415300], ["batch", 0x084144cb],
        ["oneShot", 0x083f978b],
        ["submit", 0x083fa5df], ["submitted", 0x083fa5e4],
        ["submit", 0x083f97dd], ["submitted", 0x083f97e2]
    ];
    const providerSites = [
        ["preadReturn", 0x6b302], ["aprRead", 0xa420], ["aprReturn", 0xa5da]
    ];
    const control = host.namespace.Debugger.Utility.Control;
    for (const [module, points] of [["retail", sites], ["libkernel", providerSites]]) {
        for (const [event, address] of points) {
            const rva = address + (module === "retail" ? 0x10000 : 0);
            events.set(address, event);
            const command = `bu /w "@$worldStreamingProbe(${hex(address)})" ${module}+${hex(rva)}`;
            for (const line of control.ExecuteCommand(command)) {
                host.diagnostics.debugLog(line + "\n");
            }
        }
    }
    return "World probe armed for first matching range. FXDB control uses the normal breakpoints.";
}

function initializeScript() {
    return [
        new host.functionAlias(worldProbe, "worldStreamingProbe"),
        new host.functionAlias(installWorldProbe, "installWorldStreamingProbe")
    ];
}
