import { useMemo, useState } from 'react';
import { Link, useSearchParams } from 'react-router-dom';
import { useBuild } from '../App';
import { data, entryById, EVIDENCE_TEXT, groupKey, groupName, hasVerifiedHook, importTraceLabels, membersOf, TODO, UNASSIGNED, type GroupKind } from '../data';

const LIMIT = 200;
const KINDS = ['function', 'site', 'data', 'vtable', 'table'];

function GroupList({ kind, title }: { kind: GroupKind; title: string }) {
  const ids = kind === 'lib' ? [...data.libraries.map((l) => l.id), UNASSIGNED] : data.modules.map((m) => m.id);
  return (
    <section>
      <h4>{title}</h4>
      <ul className="groups">
        {ids.map((id) => {
          const n = membersOf(kind, id).length;
          return (
            <li key={id} className={n ? '' : 'none'}>
              <Link to={`/group/${kind}/${id}`}>{groupName(kind, id)}</Link>
              <span>{n}</span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

export function HomePage() {
  const build = useBuild();
  const [params, setParams] = useSearchParams();
  const [q, setQ] = useState('');
  const [kind, setKind] = useState('');
  const todo = TODO[params.get('todo') ?? ''] ? params.get('todo')! : '';
  const setTodo = (key: string) => setParams(key && key !== todo ? { todo: key } : {});

  const todoCounts = useMemo(() => Object.fromEntries(Object.entries(TODO).map(([k, t]) => [k, data.entries.filter(t.test).length])), []);
  const shown = useMemo(() => {
    const t = q.trim().toLowerCase();
    return data.entries.filter(
      (e) =>
        (!kind || e.kind === kind) &&
        (!todo || TODO[todo].test(e)) &&
        (!t ||
          e.name.toLowerCase().includes(t) ||
          e.id.includes(t) ||
          e.aliases.some((a) => a.toLowerCase().includes(t)) ||
          Object.values(e.addresses).some((a) => a.va.toLowerCase().includes(t) || a.related.some((r) => r.va.toLowerCase().includes(t)))),
    );
  }, [q, kind, todo]);

  return (
    <div className="frame two">
      <nav className="side">
        <GroupList kind="lib" title="Libraries" />
        <GroupList kind="mod" title="Modules" />
      </nav>
      <main className="page">
        <h1 className="plain">Browse entries</h1>
        <p className="lead">
          Find sites in your own copy of the binary. <b>Hook verified</b> means the hook is installed on the pinned build.
          AnyKyty counts cover traced imports in one reference run on ps5-1.00. Site and function counts can overlap.
        </p>

        <h4>Map filters</h4>
        <div className="todo">
          {Object.entries(TODO).map(([k, t]) => (
            <button key={k} type="button" aria-pressed={todo === k} onClick={() => setTodo(k)}>
              {t.label}
              <b>{todoCounts[k]}</b>
            </button>
          ))}
        </div>

        <div className="filters">
          <input className="search" type="search" value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search names, aliases, ids and addresses" aria-label="Search" />
          <select value={kind} onChange={(e) => setKind(e.target.value)} aria-label="Kind">
            <option value="">All kinds</option>
            {KINDS.map((k) => <option key={k} value={k}>{k}</option>)}
          </select>
          <span className="muted">
            {shown.length > LIMIT ? `Showing the first ${LIMIT} of ${shown.length}` : `${shown.length} of ${data.entries.length}`}
          </span>
        </div>

        <table>
          <thead>
            <tr><th>Name</th><th>Kind</th><th>Address</th><th>Library</th><th>Module</th><th>Role evidence</th></tr>
          </thead>
          <tbody>
            {shown.slice(0, LIMIT).map((e) => (
              <tr key={e.id}>
                <td className="mono"><Link to={`/entry/${e.id}`}>{e.name}</Link></td>
                <td>{e.kind}</td>
                <td>
                  <span className="mono">{e.addresses[build]?.va ?? <span className="warn">not resolved</span>}</span>
                  {hasVerifiedHook(e) && <div className="strong">Hook verified{build !== 'ps5-1.00' && ' on ps5-1.00'}</div>}
                  {importTraceLabels(e).map(label => <div key={label} className="small"><span className="tag">AnyKyty</span> {label}</div>)}
                </td>
                <td><Link to={`/group/lib/${groupKey(e, 'lib')}`}>{groupName('lib', groupKey(e, 'lib'))}</Link></td>
                <td><Link to={`/group/mod/${e.module}`}>{groupName('mod', e.module)}</Link></td>
                <td className={e.evidence.level === 'unreviewed' ? 'warn' : ''}>{EVIDENCE_TEXT[e.evidence.level]}</td>
              </tr>
            ))}
            {!shown.length && <tr><td colSpan={6} className="muted">No entries match.</td></tr>}
          </tbody>
        </table>

        {data.slotMismatches.length > 0 && (
          <section className="block">
            <h2>Library conflicts</h2>
            <p className="muted">Entries whose address sits inside one library's link slot but that are filed under another.</p>
            <ul className="work">
              {data.slotMismatches.map((w, i) => (
                <li key={i}>
                  <Link className="mono" to={`/entry/${w.id}`}>{entryById.get(w.id)?.name ?? w.id}</Link>
                  <span>{w.msg}</span>
                </li>
              ))}
            </ul>
          </section>
        )}
      </main>
    </div>
  );
}
