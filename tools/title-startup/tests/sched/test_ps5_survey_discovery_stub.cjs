// Forced discovery mode: a terminal UD2 becomes an RPCS3-style stub return (rax=0, leave the rbp
// frame) instead of SURVEY_STOP. Runs the real ps5Survey handler without CDB or a title.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const survey = fs.readFileSync(path.join(__dirname, '../../../boot/ps5-survey.js'), 'utf8');

const base = 0x3f0000, ip = 0x104c0ca6, rsp = 0x8000, rbp = 0x8100, ret = 0x00500123, savedRbp = 0x8200;
const commands = [], events = [];
const c = vm.createContext({host: {diagnostics: {debugLog: () => {}}}});
vm.runInContext(survey, c);
Object.assign(c, {
    context: () => ({tid: '1', teb: '2', rip: ip, rsp, rbp, regs: {}}),
    exception: () => ({code: 0xc000001d, ip}),
    image: () => ({base, end: 0x12000000}),
    codeAddress: () => true,
    tryRead: addr => (addr === ip ? [0x0f, 0x0b] : [0xeb, 0xfc]),
    ptr: addr => (addr === rbp + 8 ? ret : addr === rbp ? savedRbp : 0),
    stackBounds: () => ({source: 'fixture', top: 0x9000}),
    callers: () => ({}),
    rowFor: () => ({status: 'none'}),
    guardMessage: () => null,
    command: cmd => commands.push(cmd),
    log: (tag, fields) => events.push([tag, fields]),
});
c.surveyDiscovery();
c.ps5Survey(0);
const tags = events.map(e => e[0]);
assert.ok(!tags.includes('SURVEY_STOP'), 'discovery must not stop on a terminal UD2: ' + tags);
const stub = events.find(e => e[0] === 'SURVEY_STUB_RETURN');
assert.ok(stub, 'expected SURVEY_STUB_RETURN, got ' + tags);
assert.equal(stub[1].reason, 'terminal-ud2');
assert.deepEqual(commands, ['r rax=0', 'r rbp=0x8200', 'r rsp=0x8110', 'r rip=0x500123', 'r @$t19=1']);
console.log('survey discovery: terminal UD2 stub-returns to the caller with rax=0');
