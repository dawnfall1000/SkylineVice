import { Link, useParams } from 'react-router-dom';
import { useBuild } from '../App';
import { data, downloadGhidraScript, downloadIdaScript, downloadJson, entryById, EVIDENCE_TEXT, groupDescription, groupKey, groupName, hasVerifiedHook, importTraceLabels, isDraft, libById, membersOf, modById, SOURCE_TEXT, UNASSIGNED, type GroupKind } from '../data';

export function GroupPage() {
  const { kind: rawKind = '', id = '' } = useParams();
  const build = useBuild();
  const kind = rawKind as GroupKind;
  const known = (kind === 'lib' && (id === UNASSIGNED || libById.has(id))) || (kind === 'mod' && modById.has(id));
  if (!known) return <main className="page"><h1 className="plain">No such group</h1><Link to="/">Back to browse</Link></main>;

  const members = membersOf(kind, id);
  const inside = new Set(members.map((e) => e.id));
  const edges = data.entries.flatMap((e) => e.calls.map((c) => ({ from: e, to: entryById.get(c.to)! })));
  const leaving = edges.filter((e) => inside.has(e.from.id) && !inside.has(e.to.id));
  const entering = edges.filter((e) => !inside.has(e.from.id) && inside.has(e.to.id));
  const lib = kind === 'lib' ? libById.get(id) : undefined;
  const slot = lib?.slots?.[build];
  const other: GroupKind = kind === 'lib' ? 'mod' : 'lib';

  const Boundary = ({ rows }: { rows: typeof edges }) =>
    rows.length ? (
      <ul className="links">
        {rows.map((e) => (
          <li key={`${e.from.id}>${e.to.id}`}>
            <span><Link className="mono" to={`/entry/${e.from.id}`}>{e.from.name}</Link> calls <Link className="mono" to={`/entry/${e.to.id}`}>{e.to.name}</Link></span>
          </li>
        ))}
      </ul>
    ) : <p className="muted">None recorded.</p>;

  return (
    <div className="frame entry">
      <main className="page">
        <div className="crumbs"><Link to="/">Browse</Link> / {kind === 'lib' ? 'Library' : 'Module'}</div>
        <h1 className="plain">{groupName(kind, id)}</h1>
        <p className="role">{groupDescription(kind, id)}</p>
        <div className="meta">
          <span><b>Entries</b> {members.length}</span>
          {kind === 'lib' && id !== UNASSIGNED && <span><b>Link slot, {build}</b> <span className="mono">{slot ? slot.join(' to ') : 'not recorded'}</span></span>}
          {lib?.identify && <span><b>Identify by</b> {lib.identify}</span>}
        </div>

        <section className="block">
          <h2>Members</h2>
          {members.some(e => e.importTrace) && <p className="muted small">AnyKyty counts cover traced imports in one ps5-1.00 reference run. Site and function counts can overlap.</p>}
          {members.length > 300 && <p className="muted">Showing the first 300 of {members.length}. The exports include all of them.</p>}
          {members.length ? (
            <table>
              <thead><tr><th>Name</th><th>Address</th><th>{kind === 'lib' ? 'Module' : 'Library'}</th>{kind === 'lib' && <th>Assigned by</th>}<th>Role evidence</th><th>Anchor</th></tr></thead>
              <tbody>
                {members.slice(0, 300).map((e) => (
                  <tr key={e.id}>
                    <td className="mono"><Link to={`/entry/${e.id}`}>{e.name}</Link></td>
                    <td>
                      <span className="mono">{e.addresses[build]?.va ?? <span className="warn">not resolved</span>}</span>
                      {importTraceLabels(e).map(label => <div key={label} className="small"><span className="tag">AnyKyty</span> {label}</div>)}
                    </td>
                    <td><Link to={`/group/${other}/${groupKey(e, other)}`}>{groupName(other, groupKey(e, other))}</Link></td>
                    {kind === 'lib' && <td>{SOURCE_TEXT[e.library.source]}</td>}
                    <td>{EVIDENCE_TEXT[e.evidence.level]}</td>
                    <td>{hasVerifiedHook(e)
                      ? <span className="strong">Hook verified{build !== 'ps5-1.00' && ' on ps5-1.00'}</span>
                      : isDraft(e) ? <span className="warn">draft, no anchor</span> : 'anchored'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          ) : <p className="muted">No entries yet. The group is defined so new entries can be filed under it.</p>}
        </section>

        <section className="block">
          <h2>Boundary</h2>
          <p className="muted">Calls that cross the edge of this group. This is the surface the rest of the engine sees.</p>
          <div className="pair">
            <div><h3>Leaving</h3><Boundary rows={leaving} /></div>
            <div><h3>Entering</h3><Boundary rows={entering} /></div>
          </div>
          <p><Link to={`/map?group=${kind}:${id}`}>Isolate on the function map</Link></p>
        </section>
      </main>

      <aside className="rail">
        <h4>Apply to your database</h4>
        <button type="button" className="wide" disabled={!members.length} onClick={() => downloadIdaScript(id, members, build)}>IDA script, this group</button>
        <button type="button" className="wide" disabled={!members.length} onClick={() => downloadGhidraScript(id, members, build)}>Ghidra script, this group</button>
        <button type="button" className="wide" disabled={!members.length} onClick={() => downloadJson(id, members)}>JSON, this group</button>
        <p className="muted small">Names and comments only. You supply the binary.</p>
        <h4>Contribute</h4>
        <p className="muted small">Groups are defined in <span className="mono">data/modules.yaml</span>.</p>
      </aside>
    </div>
  );
}
