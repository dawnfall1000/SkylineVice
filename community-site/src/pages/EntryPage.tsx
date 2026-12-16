import { useState } from 'react';
import { Link, useParams } from 'react-router-dom';
import { useBuild } from '../App';
import { callNote, callersOf, childrenOf, downloadIdaScript, downloadGhidraScript, downloadJson, entryById, EVIDENCE_TEXT, groupKey, groupName, hasVerifiedHook, importTraceLabels, isDraft, SOURCE_TEXT } from '../data';

function Copy({ text }: { text: string }) {
  const [done, setDone] = useState(false);
  return (
    <button
      type="button"
      className="copy"
      onClick={() => {
        void navigator.clipboard?.writeText(text);
        setDone(true);
        setTimeout(() => setDone(false), 1200);
      }}
    >
      {done ? 'copied' : 'copy'}
    </button>
  );
}

const Unknown = () => <span className="warn">Not documented yet</span>;

export function EntryPage() {
  const { id = '' } = useParams();
  const build = useBuild();
  const [view, setView] = useState<'entry' | 'data'>('entry');
  const e = entryById.get(id);
  if (!e) return <main className="page"><h1 className="plain">No entry with id {id}</h1><Link to="/">Back to browse</Link></main>;

  const addr = e.addresses[build];
  const operations = build === 'ps5-1.00' ? e.rendererCalls : undefined;
  const scoped = !!operations?.length && (!e.use.inputs || !e.use.outputs);
  const scopeText = 'The documented behavior covers the renderer calls below. The full caller contract is still open.';
  const lib = groupKey(e, 'lib');
  const callers = callersOf.get(e.id) ?? [];
  const kids = childrenOf.get(e.id) ?? [];
  const traceLabels = importTraceLabels(e);

  return (
    <div className="frame entry">
      <main className="page">
        <div className="crumbs">
          <Link to={`/group/lib/${lib}`}>{groupName('lib', lib)}</Link> / <Link to={`/group/mod/${e.module}`}>{groupName('mod', e.module)}</Link> / {e.id}
        </div>
        <h1>{e.name}</h1>
        {!e.use.implementation && <p className="role">{e.use.role ?? (scoped ? scopeText : <span className="muted">No description yet.</span>)}</p>}
        <div className="meta">
          <span><b>Kind</b> {e.kind}</span>
          {hasVerifiedHook(e) && <span className="strong">Hook verified{build !== 'ps5-1.00' && ' on ps5-1.00'}</span>}
          <span><b>Role evidence</b> <span className={e.evidence.level === 'unreviewed' ? 'warn strong' : 'strong'}>{EVIDENCE_TEXT[e.evidence.level]}</span></span>
          {e.aliases.length > 0 && <span><b>Also known as</b> <span className="mono">{e.aliases.join(', ')}</span></span>}
          {isDraft(e) && <span className="warn strong">Draft: no anchor yet</span>}
          {e.hook && <span className="warn strong">Name may describe a project hook</span>}
        </div>

        {traceLabels.length > 0 && <>
          <div className="meta">
            <Link className="tag" to="/?todo=traced-imports">AnyKyty · ps5-1.00</Link>
            {traceLabels.map(label => <span key={label} className="strong">{label}</span>)}
          </div>
          <p className="muted small">
            One reference run captured calls to traced imports. Site counts refer to the exact decoded instruction.
            Function counts cover distinct call sites inside the function and can include those same calls.
            These counts cannot establish how often the function ran or whether the native renderer executed it.
          </p>
        </>}

        <div className="views" role="tablist">
          <button role="tab" aria-selected={view === 'entry'} onClick={() => setView('entry')}>Entry</button>
          <button role="tab" aria-selected={view === 'data'} onClick={() => setView('data')}>Data</button>
        </div>

        {view === 'data' ? (
          <>
            <p className="muted">Generated from <span className="mono">{e.source}</span>.</p>
            <pre className="code">{JSON.stringify(e, null, 2)}</pre>
          </>
        ) : (
          <>
            <div className="halves">
              <section className="half">
                <h2>Locate</h2>
                <p className="sub">{hasVerifiedHook(e)
                  ? 'The staged executable confirms an installed hook on the pinned build (ps5-1.00). Runtime execution and review of the site’s role are tracked separately.'
                  : 'Find this site in your own copy of the binary.'}</p>
                {isDraft(e) && <p className="warn">Only the address is recorded so far.</p>}
                {e.anchors.map((a, i) => (
                  <div key={i}>
                    <h3><span className="tag">{a.type}</span>Anchor</h3>
                    <ol>{a.steps.map((s, j) => <li key={j}>{s}</li>)}</ol>
                    {a.expect && <p className="muted">Expect: {a.expect}</p>}
                  </div>
                ))}
                <h3>Addresses for <span className="mono">{build}</span></h3>
                {addr ? (
                  <table>
                    <thead><tr><th>Site</th><th>ELF VA</th></tr></thead>
                    <tbody>
                      <tr><td>Entry</td><td className="mono">{addr.va}<Copy text={addr.va} /></td></tr>
                      {addr.related.map((r) => (
                        <tr key={r.va}><td>{r.label}</td><td className="mono">{r.va}<Copy text={r.va} /></td></tr>
                      ))}
                    </tbody>
                  </table>
                ) : (
                  <p className="warn">No address recorded for this build.</p>
                )}
              </section>

              <section className="half">
                <h2>Use</h2>
                {scoped ? <p>Expand a call to see its inputs, outputs and location.</p> : <>
                <p className="sub">{e.use.role ?? 'What the site does and how to work with it.'}</p>
                <h3>{e.use.implementation ? 'Installed hook' : 'Contract'}</h3>
                <dl>
                  <dt>Inputs</dt><dd>{e.use.inputs ?? <Unknown />}</dd>
                  <dt>Outputs</dt><dd>{e.use.outputs ?? <Unknown />}</dd>
                  {e.use.implementation && <><dt>Implementation</dt><dd className="mono" style={{overflowWrap:'anywhere'}}>{e.use.implementation}</dd></>}
                  {e.use.coverageSource && <><dt>Coverage evidence</dt><dd className="mono" style={{overflowWrap:'anywhere'}}>{e.use.coverageSource}</dd></>}
                  <dt>Gates</dt>
                  <dd>{e.use.gates.length ? <ul className="plainlist">{e.use.gates.map((g, i) => <li key={i}>{g}</li>)}</ul> : 'None recorded'}</dd>
                </dl>
                </>}
                {operations && <><h3>Covered renderer calls</h3>
                  {operations.map(({owner, target, sites}) => {
                    const op = entryById.get(owner)!;
                    const callee = entryById.get(target)!;
                    return <details key={owner + '/' + target} open={operations.length === 1}>
                      <summary>{callee.name} · {sites.length} {sites.length === 1 ? 'site' : 'sites'}</summary>
                      <p className="mono" style={{overflowWrap:'anywhere'}}>{sites.join(', ')}</p>
                      <p>Original target <Link to={'/entry/' + target}>{callee.name}</Link></p>
                      {owner !== target && <p>Covered by <Link to={'/entry/' + owner}>{op.name}</Link></p>}
                      <p>{op.use.role}</p>
                      <dl>
                        <dt>Inputs</dt><dd>{op.use.inputs}</dd>
                        <dt>Outputs</dt><dd>{op.use.outputs}</dd>
                      </dl>
                    </details>;
                  })}
                </>}
                <h3>Grouping</h3>
                <dl>
                  <dt>Library</dt><dd><Link to={`/group/lib/${lib}`}>{groupName('lib', lib)}</Link> ({SOURCE_TEXT[e.library.source]})</dd>
                  <dt>Module</dt><dd><Link to={`/group/mod/${e.module}`}>{groupName('mod', e.module)}</Link></dd>
                </dl>
                {e.use.notes && (<><h3>Notes</h3><p>{e.use.notes}</p></>)}
              </section>
            </div>

            <section className="block">
              <h2>Call context</h2>
              {e.parent && (
                <p>
                  Inside{' '}
                  {e.parent.id ? <Link className="mono" to={`/entry/${e.parent.id}`}>{entryById.get(e.parent.id)!.name}</Link> : <>a function without an entry at <span className="mono">{e.parent.va}</span></>}.
                </p>
              )}
              {kids.length > 0 && (
                <>
                  <h3>Named sites inside this function ({kids.length})</h3>
                  <ul className="links cols">{kids.map((k) => <li key={k.id}><Link className="mono" to={`/entry/${k.id}`}>{k.name}</Link><small>{k.addresses[build]?.va}</small></li>)}</ul>
                </>
              )}
              <div className="pair">
                <div>
                  <h3>Calls</h3>
                  {e.calls.length ? (
                    <ul className="links">{e.calls.map((c) => <li key={c.to}><Link className="mono" to={`/entry/${c.to}`}>{entryById.get(c.to)!.name}</Link><small>{callNote(c)}</small></li>)}</ul>
                  ) : <p className="muted">None recorded.</p>}
                </div>
                <div>
                  <h3>Called by</h3>
                  {callers.length ? (
                    <ul className="links">{callers.map(({ from, call }) => <li key={from.id}><Link className="mono" to={`/entry/${from.id}`}>{from.name}</Link><small>{callNote(call)}</small></li>)}</ul>
                  ) : <p className="muted">None recorded.</p>}
                </div>
              </div>
              <p><Link to={`/map?select=${e.id}`}>Show on the function map</Link></p>
            </section>

            <section className="block">
              <h2>Evidence and limits</h2>
              <div className="limits">
                <p><b>{EVIDENCE_TEXT[e.evidence.level]}.</b> {e.evidence.limits ?? 'No limits recorded.'}</p>
              </div>
            </section>
          </>
        )}
      </main>

      <aside className="rail">
        <h4>Apply to your database</h4>
        <button type="button" className="wide" onClick={() => downloadIdaScript(e.id, [e], build)}>IDA script, this entry</button>
        <button type="button" className="wide" onClick={() => downloadGhidraScript(e.id, [e], build)}>Ghidra script, this entry</button>
        <button type="button" className="wide" onClick={() => downloadJson(e.id, e)}>JSON, this entry</button>
        <p className="muted small">Names and comments only. You supply the binary.</p>
        <h4>Contribute</h4>
        <p className="muted small">Edit <span className="mono">{e.use.contractFile ?? e.source}</span> and open a pull request.</p>
      </aside>
    </div>
  );
}
