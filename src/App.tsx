import { lazy, Suspense, useEffect, useState, type ComponentType } from 'react';
import { APP_TOOLS, canonicalizeUrl, navigate, pathForRoute, readRoute, type AppRoute, type AppToolId } from './core/routing';
import { APP_NAME, isDesktop } from './core/platform';
import HomePage from './HomePage';
import './App.css';

const TOOL_COMPONENTS: Record<AppToolId, ComponentType> = {
  timelapse: lazy(() => import('./tools/GcodeTimelapse')),
  optimizer: lazy(() => import('./tools/PrintOptimizer')),
  leg: lazy(() => import('./tools/QuadrupedLeg')),
  hirth: lazy(() => import('./tools/HirthCoupling')),
  assets: lazy(() => import('./tools/ImageAssets')),
  image3d: lazy(() => import('./tools/ImageTo3d')),
  perfboard: lazy(() => import('./tools/Perfboard')),
  simplify: lazy(() => import('./tools/ModelSimplifier')),
  pcb: lazy(() => import('./tools/PcbGcodeViewer')),
};

export default function App() {
  const [route, setRouteState] = useState<AppRoute>(readRoute);
  // Tools mount on first visit and stay mounted, so switching keeps their state.
  const [visited, setVisited] = useState<Set<AppToolId>>(() => {
    const r = readRoute();
    return new Set(r === 'home' ? [] : [r]);
  });

  useEffect(() => {
    canonicalizeUrl();
    const onNav = () => setRouteState(readRoute());
    window.addEventListener('popstate', onNav);
    window.addEventListener('hashchange', onNav);
    return () => {
      window.removeEventListener('popstate', onNav);
      window.removeEventListener('hashchange', onNav);
    };
  }, []);

  if (route !== 'home' && !visited.has(route)) {
    setVisited(new Set(visited).add(route));
  }

  useEffect(() => {
    const meta = APP_TOOLS.find((t) => t.id === route);
    document.title = meta ? `${meta.label} · ${APP_NAME}` : APP_NAME;
  }, [route]);

  const go = (next: AppRoute) => {
    navigate(next);
    setRouteState(next);
  };

  return (
    <div className={isDesktop() ? 'app-shell is-desktop' : 'app-shell'}>
      <nav className="tool-switcher" aria-label="Main tools">
        <button
          type="button"
          className={route === 'home' ? 'tool-switcher-brand active' : 'tool-switcher-brand'}
          onClick={() => go('home')}
          title="All tools"
        >
          <span className="brand-glyph" aria-hidden="true">D</span>
          {APP_NAME}
        </button>
        <div className="tool-switcher-tabs" role="tablist">
          {APP_TOOLS.map((t) => (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={route === t.id}
              className={route === t.id ? 'tool-tab active' : 'tool-tab'}
              title={t.description}
              onClick={() => go(t.id)}
            >
              <span className="tool-tab-short">{t.short}</span>
              <span className="tool-tab-label">{t.label}</span>
            </button>
          ))}
        </div>
        {!isDesktop() && (
          <div className="tool-switcher-url mono" title="Current URL">
            {pathForRoute(route)}
          </div>
        )}
      </nav>
      <div className="tool-host">
        <div className={route === 'home' ? 'tool-pane active' : 'tool-pane'} hidden={route !== 'home'}>
          <HomePage onOpen={go} />
        </div>
        {APP_TOOLS.map((t) => {
          if (!visited.has(t.id) && route !== t.id) return null;
          const Tool = TOOL_COMPONENTS[t.id];
          return (
            <div key={t.id} className={route === t.id ? 'tool-pane active' : 'tool-pane'} hidden={route !== t.id}>
              <Suspense fallback={<div className="tool-loading">Loading {t.label}…</div>}>
                <Tool />
              </Suspense>
            </div>
          );
        })}
      </div>
    </div>
  );
}
