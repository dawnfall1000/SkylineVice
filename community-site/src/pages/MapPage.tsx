import { useEffect, useMemo, useRef, useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import cytoscape, { type Core, type ElementDefinition, type LayoutOptions, type NodeSingular } from 'cytoscape';
import dagre from 'cytoscape-dagre';
import { useBuild } from '../App';
import { callNote, callersOf, data, entryById, groupDescription, groupKey, groupName, libById, SOURCE_TEXT, UNASSIGNED, type Call, type Entry, type GroupKind } from '../data';

cytoscape.use(dagre);

// The map never draws every function at once. It has four levels, each small enough to read:
//   overview  groups as boxes, calls between them added up (as a graph or as a matrix)
//   group     one group's functions, with every other group folded into one box on the calling or called side
//   link      exactly which functions of group A call which functions of group B
//   focus     one function and what is within a few calls of it
type Mode = GroupKind;
type Edge = { from: string; to: string; call: Call };
type Scope = { type: 'overview' } | { type: 'group'; id: string } | { type: 'link'; from: string; to: string } | { type: 'focus'; id: string; depth: number };
type MatrixSort = 'flow' | 'size' | 'name';
interface Ctx { mode: Mode; build: string; hubs: Set<string>; live: Edge[]; minWeight: number; showHelpers: boolean }
interface Plan { elements: ElementDefinition[]; layout: (cy: Core) => void }

const ACCENT = '#1f7a5c', ACCENT_SOFT = '#dff1e9', GREY = '#8a8d94';
const PALETTE = ['#3b6fb5', '#2f8f6b', '#b5772a', '#9a4fa8', '#b8503f', '#2f8a99', '#6f8a2f', '#7a6fb5', '#a8734f', '#4f7fa8', '#a84f7c', '#5f8f4f'];
const LIST_CAP = 30;
const DAGRE_LIMIT = 260;

// ---- the graph, computed once from the entries ----
const edges: Edge[] = data.entries.flatMap((e) => e.calls.map((c) => ({ from: e.id, to: c.to, call: c })));
const linked = new Set(edges.flatMap((e) => [e.from, e.to]));
const nodes = data.entries.filter((e) => linked.has(e.id)); // entries with no recorded call have nowhere to sit
const callerCount = (id: string) => callersOf.get(id)?.length ?? 0;
const keyOf = (id: string, mode: Mode) => groupKey(entryById.get(id)!, mode);

function groupStats(mode: Mode) {
  const size = new Map<string, number>(), names = new Map<string, string[]>();
  for (const e of nodes) {
    const g = groupKey(e, mode);
    size.set(g, (size.get(g) ?? 0) + 1);
    names.set(g, [...(names.get(g) ?? []), e.name.toLowerCase()]);
  }
  const order = [...size].sort((a, b) => b[1] - a[1]).map(([g]) => g);
  return { size, order, search: new Map([...names].map(([g, n]) => [g, n.join(' ')])) };
}
const STATS = { lib: groupStats('lib'), mod: groupStats('mod') };
const colorOf = (mode: Mode, g: string) => (g === UNASSIGNED ? GREY : PALETTE[STATS[mode].order.indexOf(g) % PALETTE.length]);
const textW = (s: string, per = 6.3) => s.length * per + 18;

function fnNode(e: Entry, ctx: Ctx, classes = ''): ElementDefinition {
  const hub = ctx.hubs.has(e.id);
  const label = hub ? `${e.name}  x${callerCount(e.id)}` : e.name;
  const va = e.addresses[ctx.build]?.va ?? '';
  return { data: { id: e.id, label, w: textW(label), color: colorOf(ctx.mode, groupKey(e, ctx.mode)), search: `${e.name} ${va}`.toLowerCase() }, classes: `fn ${hub ? 'hub ' : ''}${classes}` };
}
function groupNode(id: string, g: string, mode: Mode, note: string, classes: string): ElementDefinition {
  const name = groupName(mode, g);
  return { data: { id, key: g, label: `${name}\n${note}`, w: Math.max(textW(name, 7.4), textW(note, 6)) + 6, color: colorOf(mode, g), search: STATS[mode].search.get(g) ?? '' }, classes };
}
const fnEdge = (e: Edge): ElementDefinition => ({ data: { id: `${e.from}>${e.to}`, source: e.from, target: e.to }, classes: `inner${e.call.kind === 'reaches' ? ' hops' : ''}` });
const DAGRE = (extra: object) => ({ name: 'dagre', rankDir: 'LR', animate: false, fit: false, ...extra }) as unknown as LayoutOptions;

/** Calls between groups, added up. Calls inside a group are counted separately. */
function overviewData(ctx: Ctx) {
  const between = new Map<string, number>(), internal = new Map<string, number>();
  for (const e of ctx.live) {
    const a = keyOf(e.from, ctx.mode), b = keyOf(e.to, ctx.mode);
    if (a === b) internal.set(a, (internal.get(a) ?? 0) + 1);
    else between.set(`${a}>${b}`, (between.get(`${a}>${b}`) ?? 0) + 1);
  }
  return { groups: STATS[ctx.mode].order, between, internal };
}

/** One group's members, its internal calls, and the calls crossing its edge sorted by the group on the other side. */
function boundary(id: string, ctx: Ctx) {
  const members = nodes.filter((e) => groupKey(e, ctx.mode) === id);
  const internal: Edge[] = [], ins = new Map<string, Edge[]>(), outs = new Map<string, Edge[]>();
  for (const e of ctx.live) {
    const a = keyOf(e.from, ctx.mode), b = keyOf(e.to, ctx.mode);
    if (a === id && b === id) internal.push(e);
    else if (b === id) ins.set(a, [...(ins.get(a) ?? []), e]);
    else if (a === id) outs.set(b, [...(outs.get(b) ?? []), e]);
  }
  return { members, internal, ins, outs };
}

/** Fallback for graphs too large for the general layered layout: one column per call depth. Cycle-safe. */
function layered(ids: Set<string>, es: Edge[]) {
  const out = new Map<string, string[]>([...ids].map((id) => [id, []]));
  for (const e of es) if (ids.has(e.from) && ids.has(e.to)) out.get(e.from)!.push(e.to);
  const state = new Map<string, 1 | 2>(), forward = new Map<string, string[]>(), order: string[] = [];
  const visit = (id: string) => {
    state.set(id, 1);
    const keep = out.get(id)!.filter((t) => state.get(t) !== 1); // a call back onto the stack closes a cycle; skip it for layering
    for (const t of keep) if (!state.has(t)) visit(t);
    forward.set(id, keep);
    state.set(id, 2);
    order.push(id);
  };
  const called = new Set([...out.values()].flat());
  for (const id of ids) if (!called.has(id) && !state.has(id)) visit(id);
  for (const id of ids) if (!state.has(id)) visit(id);
  const depth = new Map([...ids].map((id) => [id, 0]));
  for (const id of order.reverse()) for (const t of forward.get(id)!) depth.set(t, Math.max(depth.get(t)!, depth.get(id)! + 1));
  const cols: string[][] = [];
  for (const id of ids) (cols[depth.get(id)!] ??= []).push(id);
  const pos = new Map<string, { x: number; y: number }>();
  let x = 0;
  for (const col of cols) {
    if (!col) continue;
    const w = Math.max(...col.map((id) => textW(entryById.get(id)!.name)));
    col.sort((a, b) => callerCount(b) - callerCount(a) || a.localeCompare(b)).forEach((id, i) => pos.set(id, { x: x + w / 2, y: i * 30 }));
    x += w + 80;
  }
  return pos;
}

/** Put the folded-group boxes in a column, each as close as possible to the functions it connects to. */
function placePorts(cy: Core, selector: string, x: number) {
  const ports = cy.nodes(selector).toArray().map((p) => {
    const ys = p.neighborhood('node').map((n) => (n as NodeSingular).position('y'));
    return { p, want: ys.reduce((s, y) => s + y, 0) / Math.max(1, ys.length) };
  }).sort((a, b) => a.want - b.want);
  if (!ports.length) return;
  let last = -Infinity;
  const ys = ports.map((o) => (last = Math.max(o.want, last + 48)));
  const shift = (ports.reduce((s, o) => s + o.want, 0) - ys.reduce((s, y) => s + y, 0)) / ports.length;
  ports.forEach((o, i) => o.p.position({ x, y: ys[i] + shift }));
}

function overviewPlan(ctx: Ctx): Plan {
  const { groups, between } = overviewData(ctx);
  const elements = groups.map((g) => groupNode(`g:${g}`, g, ctx.mode, `${STATS[ctx.mode].size.get(g)} function${STATS[ctx.mode].size.get(g) === 1 ? '' : 's'}`, 'group'));
  for (const [k, n] of between) {
    if (n < ctx.minWeight) continue;
    const [a, b] = k.split('>');
    elements.push({ data: { id: `ge:${k}`, source: `g:${a}`, target: `g:${b}`, from: a, to: b, label: String(n), width: 0.8 + Math.log2(n) * 0.9 }, classes: 'meta' });
  }
  return { elements, layout: (cy) => cy.layout(DAGRE({ nodeSep: 26, rankSep: 160, edgeSep: 14 })).run() };
}

function groupPlan(id: string, ctx: Ctx): Plan {
  const { members, internal, ins, outs } = boundary(id, ctx);
  // Functions with calls inside the group form the flow. The rest would pile up in one tall column, so they go into a sorted grid below it.
  const inFlow = new Set(internal.flatMap((e) => [e.from, e.to]));
  const loose = members.filter((e) => !inFlow.has(e.id)).sort((a, b) => a.name.localeCompare(b.name));
  const elements = [...members.map((e) => fnNode(e, ctx, inFlow.has(e.id) ? 'member core' : 'member loose')), ...internal.map(fnEdge)];
  const note = `${loose.length} with no call inside this ${ctx.mode === 'mod' ? 'module' : 'library'}, by name`;
  if (loose.length && inFlow.size) elements.push({ data: { id: 'note:loose', label: note, w: textW(note, 6.2), color: '#ffffff', search: '' }, classes: 'note' });
  const port = (side: 'in' | 'out', g: string, es: Edge[]) => {
    const pid = `${side}:${g}`;
    const theirs = new Set(es.map((e) => (side === 'in' ? e.from : e.to))).size;
    elements.push(groupNode(pid, g, ctx.mode, side === 'in' ? `${theirs} calling in` : `${theirs} called`, `port ${side}`));
    const per = new Map<string, number>();
    for (const e of es) { const m = side === 'in' ? e.to : e.from; per.set(m, (per.get(m) ?? 0) + 1); }
    for (const [m, n] of per) {
      elements.push({ data: { id: `${pid}>${m}`, source: side === 'in' ? pid : m, target: side === 'in' ? m : pid, from: side === 'in' ? g : id, to: side === 'in' ? id : g, label: n > 1 ? String(n) : '', width: 0.8 + Math.log2(n) * 0.9 }, classes: 'meta' });
    }
  };
  for (const [g, es] of ins) port('in', g, es);
  for (const [g, es] of outs) port('out', g, es);
  return {
    elements,
    layout: (cy) => {
      if (inFlow.size <= DAGRE_LIMIT) cy.elements('.core, .inner').layout(DAGRE({ nodeSep: 8, rankSep: 90 })).run();
      else { const pos = layered(inFlow, internal); cy.nodes('.core').positions((n) => pos.get(n.id())!); }
      const flow = inFlow.size ? cy.nodes('.core').boundingBox() : { x1: 0, x2: 0, y2: -70 };
      const colW = Math.max(0, ...loose.map((e) => textW(e.name))) + 22;
      const cols = Math.max(1, Math.floor(Math.max(flow.x2 - flow.x1, 1100) / colW));
      loose.forEach((e, i) => cy.getElementById(e.id).position({ x: flow.x1 + colW / 2 + (i % cols) * colW, y: flow.y2 + 80 + Math.floor(i / cols) * 30 }));
      cy.getElementById('note:loose').position({ x: flow.x1 + textW(note, 6.2) / 2, y: flow.y2 + 46 });
      const box = cy.nodes('.member').boundingBox();
      placePorts(cy, '.port.in', box.x1 - 280);
      placePorts(cy, '.port.out', box.x2 + 280);
    },
  };
}

function linkPlan(from: string, to: string, ctx: Ctx): Plan {
  const pairs = ctx.live.filter((e) => keyOf(e.from, ctx.mode) === from && keyOf(e.to, ctx.mode) === to);
  const count = (id: string) => pairs.filter((e) => e.to === id).length;
  // Two columns. Order each by where its partners sit in the other, which removes most crossings.
  const order = (list: string[], against: string[], mine: 'from' | 'to') => {
    const theirs = mine === 'from' ? 'to' : 'from';
    const index = new Map(against.map((id, i) => [id, i]));
    const score = (id: string) => { const xs = pairs.filter((e) => e[mine] === id).map((e) => index.get(e[theirs])!); return xs.reduce((s, x) => s + x, 0) / xs.length; };
    return [...list].sort((a, b) => score(a) - score(b));
  };
  let right = [...new Set(pairs.map((e) => e.to))].sort((a, b) => count(b) - count(a));
  const left = order([...new Set(pairs.map((e) => e.from))], right, 'from');
  right = order(right, left, 'to');
  const elements = [...left.map((id) => fnNode(entryById.get(id)!, ctx)), ...right.map((id) => fnNode(entryById.get(id)!, ctx)), ...pairs.map(fnEdge)];
  return {
    elements,
    layout: (cy) => {
      const widest = (ids: string[]) => Math.max(0, ...ids.map((id) => cy.getElementById(id).data('w') as number));
      const rightX = widest(left) / 2 + 260 + widest(right) / 2, rows = Math.max(left.length, right.length);
      const pos = new Map<string, { x: number; y: number }>();
      left.forEach((id, i) => pos.set(id, { x: 0, y: (i + (rows - left.length) / 2) * 30 }));
      right.forEach((id, i) => pos.set(id, { x: rightX, y: (i + (rows - right.length) / 2) * 30 }));
      cy.nodes().positions((n) => pos.get(n.id())!);
    },
  };
}

function focusPlan(id: string, depth: number, ctx: Ctx): Plan {
  // The focused function keeps all its own calls. Calls into other shared helpers stay hidden unless asked for.
  const es = ctx.showHelpers ? edges : edges.filter((e) => !ctx.hubs.has(e.to) || e.to === id || e.from === id);
  const near = new Map<string, string[]>();
  for (const e of es) { near.set(e.from, [...(near.get(e.from) ?? []), e.to]); near.set(e.to, [...(near.get(e.to) ?? []), e.from]); }
  const ids = new Set([id]);
  let frontier = [id];
  for (let d = 0; d < depth; d++) {
    const next: string[] = [];
    for (const f of frontier) for (const n of near.get(f) ?? []) if (!ids.has(n)) { ids.add(n); next.push(n); }
    frontier = next;
  }
  const shown = es.filter((e) => ids.has(e.from) && ids.has(e.to));
  return {
    elements: [...[...ids].map((i) => fnNode(entryById.get(i)!, ctx)), ...shown.map(fnEdge)],
    layout: (cy) => {
      if (ids.size <= DAGRE_LIMIT) cy.layout(DAGRE({ nodeSep: 8, rankSep: 100 })).run();
      else { const pos = layered(ids, shown); cy.nodes().positions((n) => pos.get(n.id())!); }
    },
  };
}

const STYLE = [
  { selector: 'node', style: { shape: 'round-rectangle', 'background-color': '#ffffff', 'border-width': 1.5, 'border-color': 'data(color)', label: 'data(label)', 'font-family': 'Cascadia Mono, Consolas, monospace', 'font-size': 10, 'text-valign': 'center', 'text-halign': 'center', width: 'data(w)', height: 22, color: '#2a2d34', 'min-zoomed-font-size': 6 } },
  { selector: 'node.hub', style: { 'border-style': 'double', 'border-width': 4 } },
  { selector: 'node.group, node.port', style: { 'background-color': 'data(color)', 'background-opacity': 0.14, 'border-width': 1.5, 'text-wrap': 'wrap', 'font-family': 'Segoe UI, sans-serif', 'font-size': 12, 'line-height': 1.25, height: 44, 'min-zoomed-font-size': 5 } },
  { selector: 'node.port', style: { 'border-style': 'dashed' } },
  { selector: 'edge', style: { width: 1, 'line-color': '#b3b7bf', 'target-arrow-color': '#b3b7bf', 'target-arrow-shape': 'triangle', 'arrow-scale': 0.8, 'curve-style': 'bezier', opacity: 0.85 } },
  { selector: 'edge.hops', style: { 'line-style': 'dashed' } },
  { selector: 'edge.meta', style: { width: 'data(width)', 'line-color': '#c6c9cf', 'target-arrow-color': '#c6c9cf', label: 'data(label)', 'font-size': 9, color: '#6b6f78', 'text-background-color': '#ffffff', 'text-background-opacity': 0.9, 'text-background-padding': '2px', 'min-zoomed-font-size': 6 } },
  { selector: 'edge.meta', style: { opacity: 0.4 } },
  { selector: 'node.note', style: { 'background-opacity': 0, 'border-width': 0, 'font-family': 'Segoe UI, sans-serif', 'font-size': 11, color: '#6b6f78', events: 'no' } },
  { selector: '.dim', style: { opacity: 0.1 } },
  { selector: 'node.sel', style: { 'border-width': 3, 'border-style': 'solid', 'border-color': ACCENT, 'background-color': ACCENT_SOFT, 'background-opacity': 1 } },
  { selector: 'edge.on', style: { 'line-color': ACCENT, 'target-arrow-color': ACCENT, opacity: 1, 'z-index': 10 } },
] as unknown as cytoscape.StylesheetJson;

function Matrix({ ctx, sort, onCell, onGroup }: { ctx: Ctx; sort: MatrixSort; onCell: (a: string, b: string) => void; onGroup: (g: string) => void }) {
  const { groups, between, internal } = overviewData(ctx);
  const size = STATS[ctx.mode].size;
  // "Call order": groups that mostly call others first, groups that are mostly called last.
  const lean = new Map(groups.map((g) => [g, 0]));
  for (const [k, n] of between) { const [a, b] = k.split('>'); lean.set(a, lean.get(a)! + n); lean.set(b, lean.get(b)! - n); }
  const order = [...groups].sort((a, b) => (sort === 'name' ? groupName(ctx.mode, a).localeCompare(groupName(ctx.mode, b)) : sort === 'size' ? size.get(b)! - size.get(a)! : lean.get(b)! - lean.get(a)!));
  const max = Math.max(1, ...between.values());
  return (
    <div className="matrixwrap">
      <table className="matrix">
        <thead>
          <tr>
            <th className="corner">caller, then callee across</th>
            {order.map((g) => <th key={g} className="col"><button type="button" onClick={() => onGroup(g)}>{groupName(ctx.mode, g)}</button></th>)}
          </tr>
        </thead>
        <tbody>
          {order.map((a) => (
            <tr key={a}>
              <th><button type="button" onClick={() => onGroup(a)}>{groupName(ctx.mode, a)}</button><span>{size.get(a)}</span></th>
              {order.map((b) => {
                const n = a === b ? internal.get(a) ?? 0 : between.get(`${a}>${b}`) ?? 0;
                const strength = Math.log2(n + 1) / Math.log2(max + 1);
                const title = n ? (a === b ? `${n} calls inside ${groupName(ctx.mode, a)}` : `${groupName(ctx.mode, a)} calls ${groupName(ctx.mode, b)}: ${n}`) : undefined;
                return (
                  <td key={b} className={a === b ? 'diag' : n ? 'hit' : ''} title={title} style={n && a !== b ? { background: `rgba(31,122,92,${0.12 + strength * 0.78})`, color: strength > 0.55 ? '#fff' : undefined } : undefined} onClick={n ? () => (a === b ? onGroup(a) : onCell(a, b)) : undefined}>
                    {n || ''}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function MapPage() {
  const build = useBuild();
  const [params] = useSearchParams();
  const [mode, setMode] = useState<Mode>('mod');
  const [scope, setScope] = useState<Scope>({ type: 'overview' });
  const [view, setView] = useState<'graph' | 'matrix'>('graph');
  const [matrixSort, setMatrixSort] = useState<MatrixSort>('flow');
  const [minWeight, setMinWeight] = useState(3);
  const [helperMin, setHelperMin] = useState(12);
  const [showHelpers, setShowHelpers] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);
  const [q, setQ] = useState('');
  const [drawn, setDrawn] = useState(0); // bumps after every redraw so the highlight effect reapplies
  const box = useRef<HTMLDivElement>(null);
  const cyRef = useRef<Core | null>(null);
  const matrixShown = scope.type === 'overview' && view === 'matrix';

  // A function with many callers is a shared helper. Drawing its incoming calls ties every group to every other, so they are hidden by default.
  const hubs = useMemo(() => new Set(nodes.filter((e) => callerCount(e.id) >= helperMin).map((e) => e.id)), [helperMin]);
  const ctx: Ctx = useMemo(() => ({ mode, build, hubs, minWeight, showHelpers, live: showHelpers ? edges : edges.filter((e) => !hubs.has(e.to)) }), [mode, build, hubs, minWeight, showHelpers]);

  // Links into the map: ?group=lib:<id> or mod:<id>, ?select=<entry id>.
  const link = params.toString();
  useEffect(() => {
    const [kind, id] = params.get('group')?.split(':') ?? [];
    const pick = linked.has(params.get('select') ?? '') ? params.get('select')! : null;
    if (id) { setMode(kind === 'lib' ? 'lib' : 'mod'); setScope({ type: 'group', id }); setSelected(null); }
    else if (pick) { setScope({ type: 'focus', id: pick, depth: 1 }); setSelected(pick); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [link]);

  useEffect(() => {
    const cy = cytoscape({ container: box.current, style: STYLE, minZoom: 0.05, maxZoom: 3, wheelSensitivity: 0.25 });
    cy.on('tap', 'node', (ev) => {
      const n = ev.target as NodeSingular;
      if (n.hasClass('group')) { setScope({ type: 'group', id: n.data('key') }); setSelected(null); } else setSelected(n.id());
    });
    cy.on('dbltap', 'node.port', (ev) => { setScope({ type: 'group', id: (ev.target as NodeSingular).data('key') }); setSelected(null); });
    cy.on('dbltap', 'node.fn', (ev) => { const id = (ev.target as NodeSingular).id(); setScope({ type: 'focus', id, depth: 1 }); setSelected(id); });
    cy.on('tap', 'edge.meta', (ev) => { setScope({ type: 'link', from: ev.target.data('from'), to: ev.target.data('to') }); setSelected(null); });
    cy.on('tap', (ev) => { if (ev.target === cy) setSelected(null); });
    cyRef.current = cy;
    // Keep the drawing fitted when the pane changes size (window resize, side panel, first paint).
    const watch = new ResizeObserver(() => { cy.resize(); cy.fit(undefined, 40); });
    watch.observe(box.current!);
    return () => { watch.disconnect(); cy.destroy(); cyRef.current = null; };
  }, []);

  // Redraw whenever what is shown changes.
  useEffect(() => {
    const cy = cyRef.current;
    if (!cy || matrixShown) return;
    const plan = scope.type === 'overview' ? overviewPlan(ctx) : scope.type === 'group' ? groupPlan(scope.id, ctx) : scope.type === 'link' ? linkPlan(scope.from, scope.to, ctx) : focusPlan(scope.id, scope.depth, ctx);
    cy.resize();
    cy.batch(() => { cy.elements().remove(); cy.add(plan.elements); });
    plan.layout(cy);
    cy.fit(undefined, 40);
    setDrawn((n) => n + 1);
  }, [scope, ctx, matrixShown]);

  // Selection and the filter only restyle; they never move anything.
  useEffect(() => {
    const cy = cyRef.current;
    if (!cy) return;
    const term = q.trim().toLowerCase();
    cy.batch(() => {
      cy.elements().removeClass('dim sel on');
      const sel = selected ? cy.getElementById(selected) : cy.collection();
      if (sel.nonempty()) {
        cy.elements().not(sel.closedNeighborhood()).addClass('dim');
        sel.addClass('sel');
        sel.connectedEdges().addClass('on');
      } else if (term) {
        cy.nodes().filter((n) => !(n.data('search') as string).includes(term)).addClass('dim');
        cy.edges().addClass('dim');
      }
    });
  }, [selected, q, drawn]);

  const open = (s: Scope) => { setScope(s); setSelected(s.type === 'focus' ? s.id : null); };
  const go = (id: string) => (cyRef.current?.getElementById(id).nonempty() && !matrixShown ? setSelected(id) : open({ type: 'focus', id, depth: 1 }));
  const jump = () => {
    const t = q.trim().toLowerCase();
    if (!t) return;
    const name = (e: Entry) => e.name.toLowerCase();
    const hit = nodes.find((e) => name(e) === t) ?? nodes.find((e) => name(e).startsWith(t)) ?? nodes.find((e) => name(e).includes(t) || (e.addresses[build]?.va ?? '').toLowerCase().includes(t));
    if (hit) open({ type: 'focus', id: hit.id, depth: 1 });
  };
  const switchMode = (m: Mode) => { setMode(m); if (scope.type === 'group' || scope.type === 'link') open({ type: 'overview' }); };

  const sel = selected ? entryById.get(selected) ?? null : null; // a selected folded group is highlighted but has no entry
  const overview = useMemo(() => overviewData(ctx), [ctx]);
  const edge = scope.type === 'group' ? boundary(scope.id, ctx) : null;
  const pairs = scope.type === 'link' ? ctx.live.filter((e) => keyOf(e.from, mode) === scope.from && keyOf(e.to, mode) === scope.to) : [];
  const helperList = [...hubs].sort((a, b) => callerCount(b) - callerCount(a));
  const plural = mode === 'mod' ? 'modules' : 'libraries';

  const FnItem = ({ id, small }: { id: string; small: string }) => (
    <li><button type="button" onClick={() => go(id)}>{entryById.get(id)!.name}</button><small>{small}</small></li>
  );
  function Capped<T>({ rows, render }: { rows: T[]; render: (row: T, i: number) => JSX.Element }) {
    if (!rows.length) return <p className="muted">None.</p>;
    return (<><ul>{rows.slice(0, LIST_CAP).map(render)}</ul>{rows.length > LIST_CAP && <p className="muted small">and {rows.length - LIST_CAP} more</p>}</>);
  }
  const Sides = ({ title, side, here }: { title: string; side: Map<string, Edge[]>; here: 'from' | 'to' }) => (
    <>
      <h4>{title} ({side.size})</h4>
      <Capped
        rows={[...side].sort((a, b) => b[1].length - a[1].length)}
        render={([g, es]) => (
          <li key={g}>
            <button type="button" onClick={() => open(here === 'to' ? { type: 'link', from: g, to: (scope as { id: string }).id } : { type: 'link', from: (scope as { id: string }).id, to: g })}>{groupName(mode, g)}</button>
            <small>{es.length} call{es.length > 1 ? 's' : ''}</small>
          </li>
        )}
      />
    </>
  );

  return (
    <div className="mapwrap">
      <div className="tools">
        <span>Group by</span>
        <div className="seg">
          <button type="button" aria-pressed={mode === 'mod'} onClick={() => switchMode('mod')}>Module</button>
          <button type="button" aria-pressed={mode === 'lib'} onClick={() => switchMode('lib')}>Library</button>
        </div>
        {scope.type === 'overview' && (
          <>
            <div className="seg">
              <button type="button" aria-pressed={view === 'graph'} onClick={() => setView('graph')}>Graph</button>
              <button type="button" aria-pressed={view === 'matrix'} onClick={() => setView('matrix')}>Matrix</button>
            </div>
            {view === 'graph' ? (
              <label>Hide links under <input type="number" min={1} max={50} value={minWeight} onChange={(e) => setMinWeight(Math.max(1, Number(e.target.value) || 1))} /> calls</label>
            ) : (
              <label>Sort{' '}
                <select value={matrixSort} onChange={(e) => setMatrixSort(e.target.value as MatrixSort)}>
                  <option value="flow">Call order</option><option value="size">Size</option><option value="name">Name</option>
                </select>
              </label>
            )}
          </>
        )}
        <label>Shared helper from <input type="number" min={2} max={500} value={helperMin} onChange={(e) => setHelperMin(Math.max(2, Number(e.target.value) || 2))} /> callers</label>
        <label className="check"><input type="checkbox" checked={showHelpers} onChange={(e) => setShowHelpers(e.target.checked)} /> Draw helper calls</label>
        <input className="search slim" type="search" value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') jump(); }} placeholder="Find a function, Enter to go" aria-label="Find a function" />
        {!matrixShown && <button type="button" className="plainbtn" onClick={() => cyRef.current?.fit(undefined, 40)}>Fit</button>}
      </div>

      <div className="scopebar">
        <button type="button" className="crumb" disabled={scope.type === 'overview'} onClick={() => open({ type: 'overview' })}>Overview</button>
        {scope.type === 'overview' && <span>{overview.groups.length} {plural}, {nodes.length} functions, {ctx.live.length} calls. Click a box to open it, a link to see who calls whom.</span>}
        {scope.type === 'group' && edge && <span>/ <b>{groupName(mode, scope.id)}</b>: {edge.members.length} functions, {edge.internal.length} calls inside. Dashed boxes are other {plural}: callers on the left, callees on the right. Click one to see what it touches, double-click to open it.</span>}
        {scope.type === 'link' && (
          <span>/ <button type="button" className="crumb" onClick={() => open({ type: 'group', id: scope.from })}>{groupName(mode, scope.from)}</button> calls <button type="button" className="crumb" onClick={() => open({ type: 'group', id: scope.to })}>{groupName(mode, scope.to)}</button>: {pairs.length} calls.</span>
        )}
        {scope.type === 'focus' && (
          <span>
            / around <b className="mono">{entryById.get(scope.id)!.name}</b>, within{' '}
            <select value={scope.depth} onChange={(e) => setScope({ ...scope, depth: Number(e.target.value) })} aria-label="Depth">
              <option value={1}>1 call</option><option value={2}>2 calls</option><option value={3}>3 calls</option>
            </select>
          </span>
        )}
        {!matrixShown && <span className="muted">Scroll to zoom, drag to pan. Double-click a function to centre on it.</span>}
      </div>

      <div className="work">
        <div className="canvas">
          <div className="cy" ref={box} style={{ visibility: matrixShown ? 'hidden' : 'visible' }} />
          {matrixShown && <Matrix ctx={ctx} sort={matrixSort} onCell={(a, b) => open({ type: 'link', from: a, to: b })} onGroup={(g) => open({ type: 'group', id: g })} />}
        </div>

        <aside className="panel">
          {sel ? (
            <>
              <h2>{sel.name}</h2>
              <div className="sub">{sel.addresses[build]?.va ?? 'not resolved for this build'}</div>
              <p>{sel.use.role ?? <span className="muted">No description yet.</span>}</p>
              <dl>
                {sel.use.inputs && <><dt>Inputs</dt><dd>{sel.use.inputs}</dd></>}
                {sel.use.outputs && <><dt>Outputs</dt><dd>{sel.use.outputs}</dd></>}
                <dt>Library</dt><dd>{groupName('lib', groupKey(sel, 'lib'))} ({SOURCE_TEXT[sel.library.source]})</dd>
                <dt>Module</dt><dd>{groupName('mod', sel.module)}</dd>
              </dl>
              <h4>Calls ({sel.calls.length})</h4>
              <Capped rows={sel.calls} render={(c) => <FnItem key={c.to} id={c.to} small={callNote(c)} />} />
              <h4>Called by ({callerCount(sel.id)})</h4>
              <Capped rows={callersOf.get(sel.id) ?? []} render={({ from, call }) => <FnItem key={from.id} id={from.id} small={callNote(call)} />} />
              <Link className="btn" to={`/entry/${sel.id}`}>Open entry</Link>
              <button type="button" className="btn quiet" onClick={() => open({ type: 'focus', id: sel.id, depth: 1 })}>Centre map here</button>
            </>
          ) : scope.type === 'group' && edge ? (
            <>
              <h2 className="plain">{groupName(mode, scope.id)}</h2>
              <div className="sub">
                {mode === 'mod' ? 'Functional module label' : libById.get(scope.id)?.slots?.[build] ? `Link slot ${libById.get(scope.id)!.slots![build].join(' to ')}` : 'No link slot for this build'}
              </div>
              <p>{groupDescription(mode, scope.id)}</p>
              <Sides title="Called from" side={edge.ins} here="to" />
              <Sides title="Calls into" side={edge.outs} here="from" />
              <Link className="btn" to={`/group/${mode}/${scope.id}`}>Open group page</Link>
            </>
          ) : scope.type === 'link' ? (
            <>
              <h2 className="plain">{groupName(mode, scope.from)} calls {groupName(mode, scope.to)}</h2>
              <h4>Calls ({pairs.length})</h4>
              <Capped rows={pairs} render={(e) => <FnItem key={`${e.from}>${e.to}`} id={e.to} small={`from ${entryById.get(e.from)!.name}`} />} />
            </>
          ) : (
            <>
              <h2 className="plain">How to read this</h2>
              <p>Each box is a {mode === 'mod' ? 'module' : 'library'}. A link from A to B means functions in A call functions in B; the number is how many calls.</p>
              <p className="muted">Open a box to see its functions. Open a link to see exactly who calls whom. The matrix shows the same totals without lines.</p>
              <h4>Shared helpers ({helperList.length})</h4>
              <p className="muted small">Functions with {helperMin} or more callers. Calls into them are not drawn unless you switch them on.</p>
              <Capped rows={helperList} render={(id) => <FnItem key={id} id={id} small={`${callerCount(id)} callers`} />} />
            </>
          )}
        </aside>
      </div>
    </div>
  );
}
