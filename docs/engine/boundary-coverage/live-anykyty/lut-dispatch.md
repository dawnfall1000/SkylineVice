# PO-16 row 94 LUT compute dispatch

[Engine call order and slots](../batch-live1/AO1-po16-calls.md) come from
06492830. City23 selected CS952, seven CS955 calls and CS957. Its five
sampled slots referred to a single mounted TXD publication. The nine 33³
RGBA16F targets were bank IDs 47h through 4Eh and 51h.

The City25 recorder admits these three stages with workgroups of 8×8×1.
Local lowered modules in target/shader-r63/span/base/spv have one image
write and zero image reads each. CS952 has five sample operations. The
mounted program must independently classify each destination as write-only.
The call uses 5×5×33 groups. Dynamic samplers, scalar words and other
unverified selections remain explicit refusals.

Before writing any target the caller checks all nine joins, unique output
images, absence of sample/output aliasing and completion of the exact
eager TXD uploads. The immutable volume lease imports the uploader's
whole-image read-only state once. A later transition or partial upload
cannot be replaced with this initial state. The final lease releases the
tracker before destroying the resource.

Each F134 record uses a fresh 2,704-byte storage range with a flushed
host write. The frame recording retains the range and image leases.
The image tracker orders alias reuse and transitions. All nine dispatch
inputs undergo the same admission checks before the first dispatch.
Errors after transitions propagate to the recording owner. Each receipt
checks frame, device, batch, stage identity and groups. A recorded batch
still needs submission, completion and downstream image verification.

## City25 boot

At epoch 1271, job 15 recorded all nine PO-16 row 94 dispatches in order
(CS952, seven CS955 calls, CS957), each with 5×5×33 groups. The receipt
reported submission pending. The chain reached row 97, then omitted
PO-27 row 194 because the active temporal owner's extent was unknown.
At epoch 1288, missing local blur inputs at PO-25 row 171 stopped job 15.

The 17 ray tracing retirements through epoch 1287 leave LUT submission,
completion and use by the next reader unverified. The local log is
`target/ps5-kyty-city25.log.err`.
