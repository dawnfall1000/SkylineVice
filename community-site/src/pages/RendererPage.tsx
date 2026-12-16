import { memo, useCallback, useLayoutEffect, useRef, useState } from 'react';
import { Link } from 'react-router-dom';
import { hierarchy, treemap, treemapBinary } from 'd3-hierarchy';
import { useBuild } from '../App';
import { data } from '../data';
import snapshot from '../../data/renderer.json';
import './renderer.css';

const titles: Record<string, string> = {
  'resource-lifecycle': 'Resource lifetime', 'resource-access': 'Resource access',
  'state-targets': 'State & targets', 'command-plumbing': 'Commands',
  'phase-job': 'Render jobs', 'draw-dispatch': 'Draw & dispatch',
  constants: 'Constants', binds: 'Bindings', 'technique-pass': 'Techniques',
  unknown: 'Unknown', 'copy-clear': 'Copy & clear', lifecycle: 'Lifecycle',
};
const labels = ['Installed hook', 'Coverage rule', 'Uncovered'];
const colors = ['#5caaff', '#e7aa38', '#46515e'];
const category: Record<string, number> = {
  'caller-entry-cut': 0, 'callee-entry-cut': 0, 'site-arm': 0,
  'caller-block-cut': 1, 'callee-covered-inside': 1, 'callee-stock-ok': 1, 'callee-stock-guard': 1, UNCOVERED: 2,
};
const names: Record<string, string> = snapshot.names;
const entries = new Map(data.entries.filter(e => e.kind === 'function')
  .map(e => [e.addresses[snapshot.build]?.va.toUpperCase().replace(/^0X/, ''), e.id]));
const byId = new Map(data.entries.map(e => [e.id, e]));
const rules: Record<string, string> = {
  'caller-block-cut': 'A patch in the caller handles this block. Other branches can still run original code.',
  'callee-covered-inside': 'The target keeps its entry and redirects specific operations inside the function.',
  'callee-stock-ok': 'The original target can run without a console renderer context.',
  'callee-stock-guard': 'The target checks renderer state before using console-specific paths.',
};
const groups = Object.entries(snapshot.groups).map(([id, rows]) => ({
  id, sites: rows.map(([va, caller, target, kind, status]) => ({
    va, caller, target, kind, status, group: id, color: category[status] ?? 2,
    search: [va, caller, target, names[caller], names[target]].join(' ').toLowerCase(),
  })),
})).sort((a,b) => b.sites.length - a.sites.length);
const all = groups.flatMap(g => g.sites);
type Site = typeof all[number];
const fmt = (n: number) => n.toLocaleString('en-US');
const covered = (sites: Site[]) => sites.filter(s => s.color !== 2).length;
function percentage(count: number, total: number, digits = 1) {
  if (!total) return '—';
  if (count === total) return '100%';
  return Math.min(99.9, 100 * count / total).toFixed(digits) + '%';
}

function FunctionName({va}: {va: string}) {
  const id = entries.get(va);
  return <div>{id ? <Link to={'/entry/' + id}>{names[va]} ↗</Link> : names[va]} <code>0x{va}</code></div>;
}

// Reserve space for the heading even for subsystems with only a few sites.
function layout<T>(items: T[], width: number, height: number, weight: (item:T) => number) {
  const root = hierarchy<T | null>(null, d => d === null ? items : null)
    .sum(d => d === null ? 0 : weight(d));
  return treemap<T | null>().size([width, height]).tile(treemapBinary).round(true)(root).leaves()
    .map(({data, x0, y0, x1, y1}) => ({item: data!, left:x0, top:y0, width:x1-x0, height:y1-y0}));
}

const Mosaic = memo(function Mosaic({scope, query, filter, inspect, zoom}: {
  scope: string; query: string; filter: number; inspect: (s: Site) => void; zoom: (id:string) => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [[w,h], resize] = useState([0,0]);
  useLayoutEffect(() => {
    const observer = new ResizeObserver(([{contentRect:r}]) => resize([r.width, r.height]));
    observer.observe(ref.current!);
    return () => observer.disconnect();
  }, []);
  const visible = groups.filter(g => !scope || g.id === scope);
  return <div ref={ref} className="rm-mosaic">
    {w > 0 && layout(visible, w, h, g => Math.max(120, g.sites.length)).map(({item:g, ...box}) => {
      const width = box.width - 6;
      const compact = width < 180 && box.height >= 60;
      const height = box.height - (compact ? 46 : 32);
      const title = titles[g.id] ?? g.id;
      const count = covered(g.sites), total = g.sites.length;
      const pct = percentage(count, total);
      const summary = `${title} · ${pct} · ${fmt(count)} of ${fmt(total)} sites covered · ${fmt(total - count)} remaining`;
      return <section key={g.id} style={box}>
        <button title={summary} aria-label={summary + (scope ? ' · Show all subsystems' : ' · Zoom in')}
          style={compact ? {display:'grid', gridTemplateColumns:'minmax(0,1fr) auto', height:40, rowGap:0, textAlign:'left'} : undefined}
          onClick={() => zoom(scope ? '' : g.id)}>
          <span style={compact ? {gridColumn:'1 / -1'} : undefined}>{title}</span> <b>{pct}</b> {scope ? '↙' : '↗'}
        </button>
        <svg width={width} height={height} role="img" aria-label={summary}>
          {layout(g.sites, width, height, () => 1).map(({item:s,left,top,width,height}) =>
            <rect key={s.va} id={'site-' + s.va} x={left} y={top} width={width} height={height}
              fill={colors[s.color]} opacity={matches(s, query, filter) ? 1 : .13}
              onClick={() => inspect(s)}>
              <title>{names[s.caller]} → {names[s.target]} · 0x{s.va} · {labels[s.color]}</title>
            </rect>)}
        </svg>
      </section>;
    })}
  </div>;
});

function matches(s: Site, query: string, filter: number) {
  return (filter < 0 || s.color === filter) && s.search.includes(query);
}

export default function RendererPage() {
  const build = useBuild();
  const [scope, setScope] = useState('');
  const [filter, setFilter] = useState(-1);
  const [text, setText] = useState('');
  const [selection, select] = useState<Site>();
  const inspector = useRef<HTMLElement>(null);
  const inspect = useCallback((site: Site) => {
    select(site);
    if (!matches(site, text.trim().toLowerCase().replace(/^0x/, ''), filter)) {
      setText('');
      setFilter(-1);
    }
    if (window.matchMedia('(max-width: 900px)').matches)
      inspector.current?.scrollIntoView({block:'center'});
  }, [text, filter]);
  if (build !== snapshot.build) return <main className="page">
    <h1 className="plain">Renderer coverage</h1>
    No scan for {build}. Select {snapshot.build} to explore the available snapshot.
  </main>;
  const sites = groups.find(g => g.id === scope)?.sites ?? all;
  const count = covered(sites);
  const query = text.trim().toLowerCase().replace(/^0x/, '');
  const results = sites.filter(s => matches(s, query, filter));
  const index = Math.max(0, selection ? results.indexOf(selection) : 0);
  const current = results[index];
  const owner = current && byId.get(data.coverageOwners[current.va]);
  return <main className="rm">
    <aside>
      <h1>Renderer coverage</h1>
      <div className="rm-source" title={snapshot.staged}>{snapshot.date} · {snapshot.scan}</div>
      <select aria-label="Subsystem" value={scope} onChange={e => setScope(e.target.value)}>
        <option value="">All subsystems</option>
        {groups.map(g => <option key={g.id} value={g.id}>{titles[g.id] ?? g.id}</option>)}
      </select>
      <div className="rm-stat"><strong>{percentage(count, sites.length, 2)}</strong>
        <span>{fmt(count)} of {fmt(sites.length)}<br/>sites covered</span></div>
      <div className="rm-strip">{colors.map((color,i) => <i key={color} style={{background:color,flex:sites.filter(s => s.color === i).length}}/>)}</div>
      {labels.map((label,i) => {
        const n = sites.filter(s => s.color === i).length;
        return <button key={label} className="rm-row" aria-pressed={i === filter} onClick={() => setFilter(filter === i ? -1 : i)}>
          <i style={{background:colors[i]}}/>{label}<b>{fmt(n)}</b><span>{percentage(n, sites.length)}</span>
        </button>;
      })}
      <p>Each tile is one call or jump into the renderer. Coverage measures static checks on the staged build. GPU execution is tracked separately.</p>
      <input type="search" placeholder="Find a function or address" aria-label="Find a function or address" value={text} onChange={e => setText(e.target.value)}/>
      <div className="rm-nav">{current ? fmt(index+1) + ' / ' + fmt(results.length) + ' sites' : 'No matching sites'}
        {[-1,1].map(d => <button key={d} disabled={results.length < 2} aria-label={d < 0 ? 'Previous site' : 'Next site'}
          onClick={() => select(results[(index+d+results.length)%results.length])}>{d < 0 ? '←' : '→'}</button>)}
      </div>
      {current && <article ref={inspector}>
        <style>{'#site-' + current.va + '{stroke:white;stroke-width:3px}'}</style>
        <b style={{color:current.color === 2 ? '#c1cbd6' : colors[current.color]}}>{titles[current.group]} · {labels[current.color]}</b>
        <FunctionName va={current.caller}/>
        <code>↓ {current.kind} @ 0x{current.va}</code>
        <FunctionName va={current.target}/>
        <code>{current.status}</code>
        {owner && <div className="rm-use">
          <Link to={'/entry/' + owner.id}>{owner.name} ↗</Link>
          <p>{owner.use.role}</p>
          <dl>
            <dt>Inputs</dt><dd>{owner.use.inputs}</dd>
            <dt>Outputs</dt><dd>{owner.use.outputs}</dd>
            {rules[current.status] && <><dt>Why covered</dt><dd>{rules[current.status]}</dd></>}
            {(owner.use.coverageSource || owner.use.implementation) &&
              <><dt>Source</dt><dd><code>{owner.use.coverageSource ?? owner.use.implementation}</code></dd></>}
          </dl>
          {current.status === 'caller-block-cut' && current.caller === '0354A0F0' &&
            <p>The terrain hook at 0x0354D2FD resumes at 0x0354E68B on success.</p>}
        </div>}
      </article>}
      <details><summary>Reading the map</summary>
        <p>Select a heading to zoom. Select a legend row to highlight its sites. Click or tap a tile to pin its caller and target. Use the arrows to step through matches.</p>
        <p>Hooks intercept a function entry or a single site. Rules check internal patches or approved stock paths. Uncovered sites have neither. Small groups get extra space for labels.</p>
      </details>
    </aside>
    <Mosaic scope={scope} filter={filter} query={query} inspect={inspect} zoom={setScope}/>
  </main>;
}
