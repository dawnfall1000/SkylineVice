import { useEffect, useMemo, useRef, useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { useBuild } from '../App';
import { data } from '../data';
import raw from '../../data/boot-flow.json?raw';
import BootLanes from './BootLanes';
import './boot-flow.css';

type Capture = {
  build:string; sha256:string; first:number;
  frames:[string,string|null,string|null][];
  paths:[number,string,number[]][];
  events:number[];
};
const trace: Capture = JSON.parse(raw);
const colors = ['#137e77', '#3363c6', '#ae5718'];
const fmt = (n:number) => n.toLocaleString('en-US');
const time = (ns:number) => (ns / 1e9).toFixed(6) + ' s';
const functions = new Map(data.entries.filter(e => e.kind === 'function')
  .map(e => [e.addresses[trace.build]?.va.slice(2), e]));
const frames = trace.frames.map(([ret, site, owner]) => {
  const entry = owner ? functions.get(owner) : undefined;
  return {ret, site, owner, entry, name:entry?.name ?? (owner ? 'Function at 0x' + owner : 'Unresolved frame')};
});
const paths = trace.paths.map(([lane, name, stack]) => {
  const chain = stack.map(i => frames[i]);
  return {lane, name, chain, search:[name, ...chain.flatMap(f => [f.name, f.ret, f.site, f.owner])].join(' ').toLowerCase()};
});
const total = trace.events.length / 2;
const times = new Float64Array(total);
const pathAt = (i:number) => paths[trace.events[2*i+1]];
for (let i=0; i<total; i++) times[i] = (i ? times[i-1] : 0) + trace.events[2*i];
const duration = times[total-1] || 1;
const threads = Array.from({length:Math.max(...paths.map(p => p.lane))+1}, (_,i) => 'Thread ' + (i+1));
const binCount = 180;
const pageSize = 100;

export default function FlowPage() {
  const build = useBuild();
  const [params, setParams] = useSearchParams();
  const [filter, setFilter] = useState('');
  const [lane, setLane] = useState(-1);
  const [group, setGroup] = useState(true);
  const active = useRef<HTMLButtonElement>(null);
  const query = filter.trim().toLowerCase().replace(/^0x/,'');
  const {indices, runs, lines} = useMemo(() => {
    const indices:number[] = [];
    const runs:{start:number; end:number}[] = [];
    const lines = threads.map((name,i) => ({name, color:colors[i % colors.length], bins:Array<number>(binCount).fill(0)}));
    const accepted = new Set(paths.filter(p => (lane < 0 || p.lane === lane) && p.search.includes(query)));
    for (let i=0; i<total; i++) {
      const p = pathAt(i);
      if (!accepted.has(p)) continue;
      lines[p.lane].bins[Math.min(binCount-1, Math.floor(times[i]/duration*binCount))]++;
      const last = runs[runs.length-1];
      if (group && last && indices[last.end] === i-1 && pathAt(i-1).lane === p.lane && pathAt(i-1).name === p.name)
        last.end++;
      else runs.push({start:indices.length, end:indices.length});
      indices.push(i);
    }
    return {indices, runs, lines};
  }, [query,lane,group]);
  const wanted = Number(params.get('seq')) - trace.first;
  const pos = Math.max(0, indices.indexOf(wanted));
  const index = indices[pos];
  const path = index === undefined ? undefined : pathAt(index);
  const selected = runs.findIndex(r => r.start <= pos && r.end >= pos);
  const page = Math.max(0, Math.floor(selected/pageSize))*pageSize;
  const pick = (i:number) => {
    if (indices[i] !== undefined) setParams({seq:String(trace.first+indices[i])}, {replace:true,preventScrollReset:true});
  };
  const seek = (fraction:number) => {
    let lo = 0, hi = indices.length - 1;
    while (lo < hi) {
      const mid = (lo+hi) >>> 1;
      if (times[indices[mid]] < duration*fraction) lo = mid+1;
      else hi = mid;
    }
    if (lo > 0 && duration*fraction-times[indices[lo-1]] < times[indices[lo]]-duration*fraction) lo--;
    pick(lo);
  };
  useEffect(() => {
    const el = active.current, list = el?.parentElement;
    if (el && list) {
      const y = el.getBoundingClientRect().top - list.getBoundingClientRect().top;
      if (y < 0 || y+el.offsetHeight > list.clientHeight) list.scrollTop += y - list.clientHeight/2;
    }
  }, [selected, runs]);
  if (build !== trace.build || data.builds.find(b => b.id === build)?.sha256 !== trace.sha256)
    return <main className="page">No boot capture for this build.</main>;
  return <main className="bf">
    <header><div><h1>Flow Map</h1><p>Graphics startup · {fmt(total)} recorded calls across {threads.length} threads</p></div>
      <span className="bf-badge">Stock Kyty · City125 · {build}</span></header>
    <section className="bf-overview">
      <div className="bf-head"><strong>Boot timeline</strong><small>0 – {time(duration)} from first call · select a time to jump</small></div>
      <BootLanes lines={lines} selected={path ? times[index]/duration : 0} onSeek={seek}/>
    </section>
    <div className="bf-tools">
      <input type="search" aria-label="Filter calls and frames" placeholder="Find a call, stack frame or address" value={filter} onChange={e=>setFilter(e.target.value)}/>
      <select aria-label="Filter thread" value={lane} onChange={e=>setLane(Number(e.target.value))}>
        <option value={-1}>All threads</option>{threads.map((name,i)=><option key={i} value={i}>{name}</option>)}
      </select>
      <label><input type="checkbox" checked={group} onChange={e=>setGroup(e.target.checked)}/> Group consecutive calls</label>
      <span>{fmt(indices.length)} calls</span>
    </div>
    {!path ? <p>No matching calls. Try another thread or search term.</p> :
      <div className="bf-split">
        <section>
          <div className="bf-head"><strong>Call order</strong><small>{fmt(page+1)}–{fmt(Math.min(page+pageSize,runs.length))} of {fmt(runs.length)}</small></div>
          {runs.length > pageSize && <div className="bf-step">
            <button disabled={!page} onClick={()=>pick(runs[page-pageSize].start)}>← Earlier</button>
            <button disabled={page+pageSize>=runs.length} onClick={()=>pick(runs[page+pageSize].start)}>Later →</button>
          </div>}
          <div className="bf-list">{runs.slice(page,page+pageSize).map(({start,end},i)=>{
            const first = indices[start], p = pathAt(first), chosen = page+i === selected;
            return <button key={first} ref={chosen ? active : null} className="bf-event" aria-pressed={chosen}
              style={{borderLeftColor:colors[p.lane % colors.length]}} onClick={()=>pick(start)}>
              <small>{time(times[first])}</small>
              <span><b>{p.name}</b><small>{threads[p.lane]} · #{trace.first+first}{end>start && '–'+(trace.first+indices[end])}</small></span>
              <em>×{fmt(end-start+1)}</em>
            </button>;
          })}</div>
        </section>
        <section>
          <div className="bf-head"><strong>Captured stack</strong><small>{threads[path.lane]} · {time(times[index])}</small></div>
          <div className="bf-step">
            <button disabled={!pos} onClick={()=>pick(pos-1)} aria-label="Previous matching call">←</button>
            <small>Sequence</small>
            <form key={index} onSubmit={e=>{
              e.preventDefault();
              const seq = Number(new FormData(e.currentTarget).get('seq'));
              setFilter(''); setLane(-1); setParams({seq:String(seq)}, {replace:true,preventScrollReset:true});
            }}>
              <input aria-label="Jump to trace sequence" type="number" name="seq" required min={trace.first} max={trace.first+total-1} defaultValue={trace.first+index}/>
              <button type="submit">Go</button>
            </form>
            <button disabled={pos===indices.length-1} onClick={()=>pick(pos+1)} aria-label="Next matching call">→</button>
          </div>
          <ol className="bf-stack">{path.chain.map((f,i)=><li key={i}>
            {f.entry ? <Link to={'/entry/'+f.entry.id}>{f.name}</Link> : <b>{f.name}</b>}
            <small>{f.site && 'Call 0x'+f.site+' · '}Return 0x{f.ret}</small>
          </li>)}<li className="bf-end"><b>{path.name}</b><small>Recorded import · #{trace.first+index}</small></li></ol>
        </section>
      </div>}
    <p className="bf-note">This capture covers AGC and VideoOut during startup. Sequence numbers give trace order across threads.
      Each stack runs from the outermost captured frame to the import. Tail calls and untraced functions may be absent.
      Groups combine adjacent calls to the same import on one thread. Use the arrows to inspect each stack.</p>
  </main>;
}
