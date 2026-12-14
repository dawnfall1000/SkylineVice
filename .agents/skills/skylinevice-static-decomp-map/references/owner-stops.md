# owner-stops

## Dedicated-owner stops (map, then replace)

A boot that stops on a refusal or UD2 inside an old dedicated owner (a module that implemented only
the idle case of a subsystem and fenced off the rest) is not fixed at the stop. Dispatch one
read-only map of the subsystem and act on it:

1. Brief the map with the model output (`docs/engine/ps5-smh-instance-pool.md` + sites.tsv): what the
   subsystem is in engine terms, every guarded/replaced site with its stock continuation classed
   (i) pure CPU, (ii) reaches a primitive with a shared owner, (iii) reaches a primitive without one,
   (iv) console context or AGC import; what the native owner publishes into title memory and who
   reads it unpatched; a replacement plan.
2. Copy the report into `docs/engine/` and commit before dispatching anything.
3. Dispatch in parallel on disjoint files: delete the dedicated owner (worker stops at any class-iv
   site), and add each missing shared owner. Read a primitive's pseudo-C yourself before briefing its
   owner; do not brief on the map's word alone.
4. Expect the map to correct the brief (wrong subsystem identity, primitive inlined instead of
   called). An arm that inlines console code (context stores, rollover copies, import clusters) is
   renderer code: it goes with the renderer entry that replaces it ("Where to cut", last case). Size
   that work with the inline-console census scanner (`tools/census/inline/scan.py`,
   `docs/engine/inline-console-census/`), whose self-check must place every console import site
   inside a replaced renderer function.

When one native path stops a second time for a shape assumption (a UI draw path, a bind builder),
commission a refusal audit of the whole path before the next boot: every `ensure!`/`bail!`/UD2
reachable from it classed KEEP-correctness / KEEP-console / SHAPE-GUARD with the generalisation that
removes it, plus silent differences from stock (model: `docs/engine/scaleform-draw-audit/`). Dispatch
the generalisations in batches by file ownership.

## Blanket UD2 stamp lists

Old installers overwrite many legacy renderer instructions with UD2. When a boot stops on one,
commission one read-only classification of the whole list (phase: init-once / teardown /
per-frame-loading / per-frame-world / unreachable; operation; shared primitive) before fixing any.
Stamps inside title render-job bodies are not fixed one by one: the native job dispatcher skips
those bodies, so arm it for world boots and fix only the stamps outside job bodies, grouped by the
shared primitive they read (scene-attachment slots, rotating roots, callback slots). Replace a
stamp with an owner only where stock reaches it with work to do (e.g. a per-frame queue that is
empty during loading and fills in world).
