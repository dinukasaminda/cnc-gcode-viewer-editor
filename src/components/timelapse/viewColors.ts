export type RouteKind = 'lift' | 'park' | 'return' | 'lower';

export const KIND_COLORS = ['', '#5d82b0', '#e0c050', '#c060c0', '#ff6ad5'];
export const ROUTE_COLORS: Record<RouteKind | 'invalid' | 'dwell', string> = {
  lift: '#f0b429',
  park: '#4fd1c5',
  return: '#ff6ad5',
  lower: '#f08c29',
  invalid: '#ff3b3b',
  dwell: '#ffffff',
};
