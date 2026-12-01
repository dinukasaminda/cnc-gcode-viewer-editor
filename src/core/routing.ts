import { isDesktop } from './platform';

export type AppToolId = 'image3d' | 'perfboard' | 'simplify' | 'pcb' | 'hirth';
export type AppRoute = 'home' | AppToolId;

export interface AppTool {
  id: AppToolId;
  path: string;
  label: string;
  short: string;
  description: string;
  /** Longer copy for the home page card. */
  blurb: string;
  category: '3D print' | 'Electronics' | 'CNC';
  /** Accent colour for the home card. */
  accent: string;
}

/** Order = order on the home page and in the tab bar. */
export const APP_TOOLS: AppTool[] = [
  {
    id: 'hirth',
    path: '/tools/hirth-coupling',
    label: 'Hirth Coupling',
    short: 'HC',
    description: 'Adjustable face-serrated joint — dimensions + 3D check',
    blurb: 'Design an indexed, bolt-adjustable serrated joint for arms and mounts. Every dimension is calculated live and shown in 3D to verify.',
    category: '3D print',
    accent: '#e0a050',
  },
  {
    id: 'image3d',
    path: '/image3d',
    label: 'Image → 3D',
    short: '2→3',
    description: 'Logo / image color regions to multi-part 3MF',
    blurb: 'Turn a logo or image into colour-separated, extruded parts with accurate dimensions and print estimates.',
    category: '3D print',
    accent: '#3d9cf0',
  },
  {
    id: 'simplify',
    path: '/simplify',
    label: '3MF Simplifier',
    short: '3MF',
    description: 'Remove small details and decimate 3MF meshes',
    blurb: 'Load a 3MF model, drop tiny details and decimate meshes before slicing.',
    category: '3D print',
    accent: '#7fd962',
  },
  {
    id: 'perfboard',
    path: '/perfboard',
    label: 'Perfboard',
    short: 'PB',
    description: 'Standard 2.54 mm dot board — measure, rectangles, pins',
    blurb: 'Map a 2.54 mm perfboard, place pins and rectangles, measure spans and export a 3MF template.',
    category: 'Electronics',
    accent: '#c792ea',
  },
  {
    id: 'pcb',
    path: '/pcb',
    label: 'PCB CNC',
    short: 'PCB',
    description: 'FlatCAM G-code board simulator',
    blurb: 'Simulate FlatCAM isolation G-code in 3D, check V-bit widths and rewrite Cut Z.',
    category: 'CNC',
    accent: '#f07178',
  },
];

export const HOME_PATH = '/';

const TOOL_ALIASES: Record<string, AppToolId> = {
  '/hirth': 'hirth',
};

export function routeFromPath(path: string): AppRoute {
  const p = path.replace(/\/+$/, '') || '/';
  if (p === '/' || p === '/home') return 'home';
  for (const t of APP_TOOLS) {
    if (p === t.path || p.startsWith(t.path + '/')) return t.id;
  }
  for (const [alias, id] of Object.entries(TOOL_ALIASES)) {
    if (p === alias || p.startsWith(alias + '/')) return id;
  }
  return 'home';
}

export function pathForRoute(route: AppRoute): string {
  if (route === 'home') return HOME_PATH;
  return APP_TOOLS.find((t) => t.id === route)?.path ?? HOME_PATH;
}

/**
 * Web uses clean paths (`/pcb`). The desktop app is served from a static
 * bundle, so it uses hash routes (`#/pcb`) that survive reloads without a
 * server-side SPA fallback.
 */
const hashRouting = () => isDesktop();

export function currentRoutePath(): string {
  if (hashRouting()) {
    const h = window.location.hash.replace(/^#/, '');
    return h.startsWith('/') ? h : '/';
  }
  return window.location.pathname;
}

export function readRoute(): AppRoute {
  return routeFromPath(currentRoutePath());
}

function urlFor(route: AppRoute): string {
  const path = pathForRoute(route);
  return hashRouting() ? `#${path}` : path;
}

export function navigate(route: AppRoute, replace = false) {
  const url = urlFor(route);
  const same = currentRoutePath().replace(/\/+$/, '') === pathForRoute(route).replace(/\/+$/, '');
  if (same && !replace) return;
  if (replace) window.history.replaceState({ route }, '', url);
  else window.history.pushState({ route }, '', url);
}

/** Canonicalize unknown / alias URLs (returns true when the URL was rewritten). */
export function canonicalizeUrl(): boolean {
  const route = readRoute();
  const canonical = pathForRoute(route);
  const current = currentRoutePath().replace(/\/+$/, '') || '/';
  if (current !== canonical) {
    navigate(route, true);
    return true;
  }
  return false;
}
