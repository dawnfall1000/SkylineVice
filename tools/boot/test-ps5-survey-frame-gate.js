// Offline fixture for the read-only post-group stall sample. No title or debugger.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const path = require("node:path");

const base = 0x8ffff0000;
const guest = (elf) => base + 0x10000 + elf;
const memory = new Map();
const messages = [];
const host = {
    memory: {readMemoryValues(addr, count, size) {
        return Array.from({length: count}, (_, i) => {
            const value = memory.get(addr + i * size);
            if (value === undefined) throw new RangeError("unmapped");
            return value;
        });
    }},
    diagnostics: {debugLog(s) { messages.push(s); }},
};
const sample = vm.runInNewContext(
    fs.readFileSync(path.join(__dirname, "ps5-survey.js"), "utf8") + "\nstallPostgroupFrameGate;", {host},
);
function capture(end = base + 0x10000000) {
    messages.length = 0;
    sample({base, end});
    assert.equal(messages.length, 1);
    const prefix = "STALL_SNAPSHOT POSTGROUP_FRAME_GATE ";
    assert.ok(messages[0].startsWith(prefix), messages[0]);
    return JSON.parse(messages[0].slice(prefix.length));
}
function word(elf, value) { memory.set(guest(elf), value); }
for (const [i, byte] of [0xe8, 0x12, 0xcb, 0xac, 0x04].entries()) word(0x0449a5c9 + i, byte);
for (const [i, byte] of [0xe8, 0xe4, 0xae, 0xe2, 0x07].entries()) word(0x0113c1f7 + i, byte);
word(0x0dcec710, 3);
word(0x0dcdb950, 4);
word(0x0d83bcb8, guest(0x0dcdb950));
word(0x0d83bcc8, 0);
word(0x0d83bc78, 0);
word(0x0d83bc60, 123);
word(0x0e7bb964, 391);
word(0x0e7bb968, 1);
word(0x0afad5f4, 1);
word(0x0afad5f5, 1);
word(0x0afad5f8, 0x1234);
word(0x0afad5ec, 17);
word(0x0e384158, 1);
word(0x0e063658, 1);
word(0x0e063be0, 1);
word(0x0e064d38, guest(0x08317040));
word(0x0ab211c0, 0x10000000);
word(0x0e427880, 1);
let out = capture();
assert.equal(out.status, "readable");
assert.equal(out.gameState, 3);
assert.equal(out.epoch, 391);
assert.equal(out.slot, 1);
assert.equal(out.request, 1);
assert.equal(out.hold, 1);
assert.equal(out.handshakeEvent, "0x1234");
assert.equal(out.callbackPaceTick, 17);
assert.equal(out.transientMode, 1);
assert.equal(out.pad0EdgeLatched, 1);
assert.equal(out.pad0Handle, 1);
assert.equal(out.padConnectCallback, "0x" + guest(0x08317040).toString(16));
assert.equal(out.loginUser0, 0x10000000);
assert.equal(out.localUserDrainGate, 1);
assert.equal(out.clockRow, 4);
assert.equal(out.clockStamp, 0);
assert.equal(out.clockTick, 123);
assert.equal(out.clockParent, "0x0");
assert.equal(capture(guest(0x0449a5c9)).status, "unverified-layout");
word(0x0449a5c9, 0xcc);
assert.equal(capture().status, "unverified-layout");
word(0x0449a5c9, 0xe8);
word(0x0113c1f7, 0xcc);
assert.equal(capture().status, "unverified-layout");
word(0x0113c1f7, 0xe8);
word(0x0dcdb950, 5);
assert.equal(capture().clockStatus, "selector-out-of-range");
word(0x0dcdb950, 4);
word(0x0d83bcb8, 0x9000);
assert.equal(capture().clockStatus, "unmatched-selector");
word(0x0d83bcb8, guest(0x0dcdb950));
memory.delete(guest(0x0d83bc78));
assert.equal(capture().clockStatus, "stamp-unreadable");
console.log("survey frame-gate fixture passed");
