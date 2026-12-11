// Exercise the real survey handler without CDB or a running title.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const source = fs.readFileSync(path.resolve(__dirname, "../../../boot/ps5-survey.js"), "utf8");
const menu = 0x08d55610;
const hdr = [0x0113d74e, 0x0113d8b8, 0x0113d911, 0x0113d953, 0x0113db06];

function run(elf, discovery) {
    const base = 0x8ffff0000;
    const ip = base + 0x10000 + elf;
    const commands = [], logs = [];
    const v = vm.createContext({});
    vm.runInContext(source, v);
    Object.assign(v, {
        context: () => ({rip: ip, rsp: 0x1000, rbp: 0x1000, tid: 4, teb: 5}),
        exception: () => ({ip, code: 0xc000001d}),
        image: () => ({base, end: base + 0x10000000}),
        codeAddress: () => true,
        tryRead: (at, count) => at === ip ? [0x0f, 0x0b] : Array(count).fill(0x90),
        nullSink: () => false,
        stackBounds: () => ({source: "fixture"}),
        callers: () => ({}),
        rowFor: () => ({status: "fixture"}),
        discoveryMode: () => discovery,
        guardMessage: () => null,
        stubReturn: () => { throw new Error("refusal has no safe stub return"); },
        command: text => commands.push(text),
        log: (tag, fields) => logs.push({tag, ...fields}),
    });
    v.ps5Survey(false);
    return {commands, logs};
}

for (const discovery of [false, true]) {
    for (const elf of [menu, ...hdr]) {
        const {commands, logs} = run(elf, discovery);
        assert.deepEqual(logs.map(({tag}) => tag), ["SURVEY", "SURVEY_STOP"]);
        assert.equal(logs[0].action, "stop");
        assert.equal(logs[0].elf, `0x${elf.toString(16)}`);
        assert.match(logs[0].refusal, elf === menu ? /ImEffect.*state 4/ : /HDR\/secondary/);
        assert.equal(logs[1].reason, "frame-callback-refusal");
        assert.deepEqual(commands, []);
    }
}
const unrelated = run(menu + 0x100, false);
assert.equal(unrelated.logs[0].action, "skip");
assert.equal(unrelated.logs[0].refusal, undefined);
assert.equal(unrelated.commands.length, 2);
console.log("PASS: six named terminal refusals in normal and discovery survey modes; unrelated UD2 unchanged");
