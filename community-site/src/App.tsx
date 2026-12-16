import { createContext, lazy, Suspense, useContext, useState } from 'react';
import { NavLink, Route, Routes } from 'react-router-dom';
import { data } from './data';
import { HomePage } from './pages/HomePage';
import { EntryPage } from './pages/EntryPage';
import { GroupPage } from './pages/GroupPage';

// The map pulls in the graph library, so it loads only when opened.
const MapPage = lazy(() => import('./pages/MapPage').then((m) => ({ default: m.MapPage })));

const RendererPage = lazy(() => import('./pages/RendererPage'));
const FlowPage = lazy(() => import('./pages/FlowPage'));

const BuildContext = createContext<string>(data.builds[0].id);
export const useBuild = () => useContext(BuildContext);

export function App() {
  const [build, setBuild] = useState(data.builds[0].id);
  return (
    <BuildContext.Provider value={build}>
      <header className="bar">
        <NavLink to="/" className="brand">
          Engine Map <small>working title</small>
        </NavLink>
        <nav className="mainnav">
          <NavLink to="/" end>Browse</NavLink>
          <NavLink to="/map">Function map</NavLink>
          <NavLink to="/flow">Flow Map</NavLink>
          <NavLink to="/renderer">Renderer</NavLink>
        </nav>
        <label className="build">
          Build
          <select value={build} onChange={(e) => setBuild(e.target.value)}>
            {data.builds.map((b) => (
              <option key={b.id} value={b.id}>{b.id}</option>
            ))}
          </select>
        </label>
      </header>
      <Routes>
        <Route path="/" element={<HomePage />} />
        <Route path="/flow" element={<Suspense fallback={<main className="page muted">Loading boot trace…</main>}><FlowPage /></Suspense>} />
        <Route path="/renderer" element={<Suspense fallback={<main className="page muted">Loading renderer…</main>}><RendererPage /></Suspense>} />
        <Route path="/map" element={<Suspense fallback={<main className="page muted">Loading the map…</main>}><MapPage /></Suspense>} />
        <Route path="/entry/:id" element={<EntryPage />} />
        <Route path="/group/:kind/:id" element={<GroupPage />} />
        <Route path="*" element={<main className="page"><h1 className="plain">Not found</h1></main>} />
      </Routes>
    </BuildContext.Provider>
  );
}
