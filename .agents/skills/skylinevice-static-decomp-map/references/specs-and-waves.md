# specs-and-waves

## From boundary map to native renderer (specs, then waves)

1. **Spec fan-out.** One read-only spec writer per subsystem of the boundary map
   (`docs/engine/renderer-boundary/subsystems.tsv`): lifetime/access/plumbing, state/targets/camera,
   binds/constants, draw/dispatch/copy/clear, frame drivers + job queue, pass catalogue. Every brief
   carries the same COMMON block (design doc, boundary files, census, existing native owners, stock
   sources, read-only rules, deliverable format) and only the scope differs. Deliverable per entry:
   engine semantics, native contract with contract id, reused owner, mirror fields, title functions
   that die, GPU-free tests, open questions each with the static fact that closes it, plus
   `entries.tsv` and an order ranked by the menu -> loading -> in-game path.
2. **Close partial specs before implementing.** A spec that comes back with unresolved rows, no
   counts or no minimum set is re-dispatched as "complete from the existing partial" (cite its
   files), on the other model family when the first one returned a quota refusal or a shallow pass.
   Later specs must align with the finished siblings' contract ids.
3. **Runtime gate values in one boot.** Branch gates the static read cannot settle (gate globals
   from the pass tables) are sampled once: probes at a per-frame callback (one probe per distinct
   instruction site, <= ~20 `name=u32[0x9<VA>]` fields each, `every=150 limit=8`), then commit the
   values next to the spec. Rare, cheap, and it does not change timing.
4. **Implementation waves.** Foundation first, in parallel on disjoint crates, coordinating through
   traits: lifetime + resource-access declaration, bind tables + constant ring, frame-graph executor.
   An executor that would skip every title job body until passes exist ships behind a default-off
   env switch so the build keeps booting. Then the passes in first-world-frame order.
5. Copy every spec into `docs/engine/native-renderer-spec/<id>/` and commit before dispatching work
   from it.
6. **Census the shared prerequisites before dispatching pass workers.** A pass can only record GPU
   work if its effects' shaders lower and a pipeline/binding provider exists for them. Run the
   shader census (`offline-shader-lowering-census`) and check the pipeline provider's program list
   for the pass's effects first; otherwise pass workers deliver well-structured skeletons that log
   and skip every draw, and the real blockers (converter classes, mesh draw side, material
   pipelines) surface only afterwards. Dispatch the prerequisite fixes in the same batch as the
   passes.
