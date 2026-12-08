import { useEffect, useRef, useState } from 'react';
import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { featureColor } from '../../core/timelapse/parser';
import type { PrinterProfile } from '../../core/timelapse/profiles';
import type { LayerInfo, RetractArrays, ToolpathArrays } from '../../core/timelapse/types';
import { KIND_COLORS, ROUTE_COLORS } from './viewColors';

export type CameraPreset = 'iso' | 'top' | 'front' | 'side';
export type CompareMode = 'original' | 'modified' | 'overlay';
import type { RouteKind } from './viewColors';
export type { RouteKind };

export interface RouteGeom {
  layer: number;
  ok: boolean;
  segments: { kind: RouteKind; from: [number, number, number]; to: [number, number, number] }[];
  dwell: [number, number, number] | null;
}

export interface ViewData {
  toolpath: ToolpathArrays;
  retracts: RetractArrays;
  layers: LayerInfo[];
  featureNames: string[];
}

export interface OccupancyView {
  w: number;
  h: number;
  x0: number;
  y0: number;
  res: number;
  rgba: Uint8ClampedArray;
}

export type PickResult = { type: 'segment'; index: number } | { type: 'route'; layer: number; kind: RouteKind; from: [number, number, number]; to: [number, number, number] };

interface Props {
  data: ViewData | null;
  layerIndex: number;
  singleLayer: boolean;
  /** visibility per kind: deposit, travel, zmove, wipe, injected */
  kindVis: boolean[];
  featureVis: boolean[];
  showRetracts: boolean;
  compare: CompareMode;
  /** Exclusive end segment while playing; null = whole layer. */
  playhead: number | null;
  profile: PrinterProfile;
  occupancy: OccupancyView | null;
  showOccupancy: boolean;
  park: { x: number; y: number; ok: boolean } | null;
  parkZ: number;
  candidates: { x: number; y: number }[];
  routes: RouteGeom[];
  /** Capture layer to highlight. */
  activeCapture: number | null;
  /** Simulated head position (playback), machine mm. */
  headPos: [number, number, number] | null;
  pickMode: boolean;
  onPick: (x: number, y: number) => void;
  onSelect: (r: PickResult | null) => void;
  selectedSegment: number | null;
  camera: { preset: CameraPreset; nonce: number };
}

const VERT = /* glsl */ `
attribute vec3 tcolor;
attribute float kind;
attribute float feature;
uniform float kindVis[5];
uniform float featVis[32];
uniform float dim;
varying vec3 vColor;
varying float vVis;
void main() {
  int k = int(kind + 0.5);
  int f = int(feature + 0.5);
  float vis = kindVis[k];
  if (k == 0) vis *= featVis[f];
  vVis = vis;
  vColor = tcolor * dim;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}`;
const FRAG = /* glsl */ `
varying vec3 vColor;
varying float vVis;
void main() {
  if (vVis < 0.5) discard;
  gl_FragColor = vec4(vColor, 1.0);
}`;

function makeMaterial() {
  return new THREE.ShaderMaterial({
    vertexShader: VERT,
    fragmentShader: FRAG,
    uniforms: {
      kindVis: { value: [1, 1, 1, 1, 1] },
      featVis: { value: new Array(32).fill(1) },
      dim: { value: 1 },
    },
  });
}

interface Ctx {
  renderer: THREE.WebGLRenderer;
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera;
  controls: OrbitControls;
  render: () => void;
  bed: THREE.Group;
  paths: { past: THREE.LineSegments; current: THREE.LineSegments; geoA: THREE.BufferGeometry; geoB: THREE.BufferGeometry; matA: THREE.ShaderMaterial; matB: THREE.ShaderMaterial } | null;
  overlay: THREE.Group;
  occ: THREE.Mesh | null;
  marker: THREE.Group;
  head: THREE.Mesh;
  sel: THREE.LineSegments;
}

function disposeGroup(g: THREE.Object3D) {
  g.traverse((o) => {
    const m = o as THREE.Mesh;
    m.geometry?.dispose?.();
    const mat = m.material as THREE.Material | THREE.Material[] | undefined;
    if (Array.isArray(mat)) mat.forEach((x) => x.dispose());
    else mat?.dispose?.();
    const tex = (mat as THREE.MeshBasicMaterial | undefined)?.map;
    tex?.dispose?.();
  });
  g.clear();
}

export default function TimelapseViewport(props: Props) {
  const hostRef = useRef<HTMLDivElement>(null);
  const ctxRef = useRef<Ctx | null>(null);
  const propsRef = useRef(props);
  const [glError, setGlError] = useState<string | null>(null);
  useEffect(() => {
    propsRef.current = props;
  });

  // ---------- setup
  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({ antialias: true });
    } catch {
      setGlError('WebGL is not available — the 3D view cannot be shown.');
      return;
    }
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setClearColor(0x0b0f14);
    host.appendChild(renderer.domElement);
    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(40, 1, 0.5, 5000);
    camera.up.set(0, 0, 1);
    camera.position.set(150, -250, 260);
    const controls = new OrbitControls(camera, renderer.domElement);
    controls.target.set(150, 150, 0);
    controls.screenSpacePanning = true;
    scene.add(new THREE.AmbientLight(0xffffff, 0.9));
    const bed = new THREE.Group();
    const overlay = new THREE.Group();
    const marker = new THREE.Group();
    scene.add(bed, overlay, marker);
    const head = new THREE.Mesh(new THREE.ConeGeometry(1.6, 5, 16), new THREE.MeshBasicMaterial({ color: 0xffffff }));
    head.rotation.x = -Math.PI / 2;
    head.visible = false;
    scene.add(head);
    const sel = new THREE.LineSegments(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ color: 0xffffff, depthTest: false }));
    sel.renderOrder = 10;
    scene.add(sel);
    let frame = 0;
    const render = () => {
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        renderer.render(scene, camera);
      });
    };
    controls.addEventListener('change', render);
    const resize = () => {
      const w = host.clientWidth || 1;
      const h = host.clientHeight || 1;
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      render();
    };
    const ro = new ResizeObserver(resize);
    ro.observe(host);
    const onLost = (e: Event) => {
      e.preventDefault();
      setGlError('The 3D view lost its graphics context. Reload the tool to continue.');
    };
    renderer.domElement.addEventListener('webglcontextlost', onLost);

    // picking
    let down: { x: number; y: number } | null = null;
    const onDown = (e: PointerEvent) => {
      down = { x: e.clientX, y: e.clientY };
    };
    const onUp = (e: PointerEvent) => {
      if (!down || Math.hypot(e.clientX - down.x, e.clientY - down.y) > 4) {
        down = null;
        return;
      }
      down = null;
      const rect = renderer.domElement.getBoundingClientRect();
      const ndc = new THREE.Vector2(((e.clientX - rect.left) / rect.width) * 2 - 1, -((e.clientY - rect.top) / rect.height) * 2 + 1);
      const p = propsRef.current;
      if (p.pickMode) {
        const ray = new THREE.Raycaster();
        ray.setFromCamera(ndc, camera);
        const hit = new THREE.Vector3();
        if (ray.ray.intersectPlane(new THREE.Plane(new THREE.Vector3(0, 0, 1), 0), hit)) p.onPick(Math.round(hit.x * 10) / 10, Math.round(hit.y * 10) / 10);
        return;
      }
      p.onSelect(pickAt(e.clientX - rect.left, e.clientY - rect.top, rect.width, rect.height, camera, p));
    };
    renderer.domElement.addEventListener('pointerdown', onDown);
    renderer.domElement.addEventListener('pointerup', onUp);

    ctxRef.current = { renderer, scene, camera, controls, render, bed, paths: null, overlay, occ: null, marker, head, sel };
    resize();
    return () => {
      cancelAnimationFrame(frame);
      ro.disconnect();
      controls.dispose();
      renderer.domElement.removeEventListener('pointerdown', onDown);
      renderer.domElement.removeEventListener('pointerup', onUp);
      renderer.domElement.removeEventListener('webglcontextlost', onLost);
      const c = ctxRef.current;
      if (c?.paths) {
        c.paths.geoA.dispose();
        c.paths.geoB.dispose();
        c.paths.matA.dispose();
        c.paths.matB.dispose();
      }
      disposeGroup(bed);
      disposeGroup(overlay);
      disposeGroup(marker);
      if (c?.occ) disposeGroup(c.occ);
      head.geometry.dispose();
      (head.material as THREE.Material).dispose();
      sel.geometry.dispose();
      (sel.material as THREE.Material).dispose();
      renderer.dispose();
      renderer.domElement.remove();
      ctxRef.current = null;
    };
  }, []);

  // ---------- bed
  const { profile } = props;
  useEffect(() => {
    const c = ctxRef.current;
    if (!c) return;
    disposeGroup(c.bed);
    const t = profile.travel;
    const grid: number[] = [];
    for (let x = Math.ceil(t.xMin / 10) * 10; x <= t.xMax; x += 10) grid.push(x, t.yMin, 0, x, t.yMax, 0);
    for (let y = Math.ceil(t.yMin / 10) * 10; y <= t.yMax; y += 10) grid.push(t.xMin, y, 0, t.xMax, y, 0);
    const gg = new THREE.BufferGeometry();
    gg.setAttribute('position', new THREE.Float32BufferAttribute(grid, 3));
    c.bed.add(new THREE.LineSegments(gg, new THREE.LineBasicMaterial({ color: 0x1c2734 })));
    // printable polygon
    const pp = profile.printable.map(([x, y]) => new THREE.Vector3(x, y, 0.01));
    const pg = new THREE.BufferGeometry().setFromPoints([...pp, pp[0]]);
    c.bed.add(new THREE.Line(pg, new THREE.LineBasicMaterial({ color: 0x3d9cf0 })));
    // travel limits (dashed)
    const tg = new THREE.BufferGeometry().setFromPoints([
      new THREE.Vector3(t.xMin, t.yMin, 0.02),
      new THREE.Vector3(t.xMax, t.yMin, 0.02),
      new THREE.Vector3(t.xMax, t.yMax, 0.02),
      new THREE.Vector3(t.xMin, t.yMax, 0.02),
      new THREE.Vector3(t.xMin, t.yMin, 0.02),
    ]);
    const tl = new THREE.Line(tg, new THREE.LineDashedMaterial({ color: 0x8a9bb0, dashSize: 4, gapSize: 3 }));
    tl.computeLineDistances();
    c.bed.add(tl);
    // excluded zones
    for (const z of profile.excluded) {
      const m = new THREE.Mesh(new THREE.PlaneGeometry(z.w, z.h), new THREE.MeshBasicMaterial({ color: 0xf07178, transparent: true, opacity: 0.25, depthWrite: false }));
      m.position.set(z.x + z.w / 2, z.y + z.h / 2, 0.03);
      c.bed.add(m);
    }
    // axis labels
    const axis = (from: THREE.Vector3, to: THREE.Vector3, color: number) => {
      const g = new THREE.BufferGeometry().setFromPoints([from, to]);
      c.bed.add(new THREE.Line(g, new THREE.LineBasicMaterial({ color })));
    };
    axis(new THREE.Vector3(t.xMin, t.yMin, 0.05), new THREE.Vector3(t.xMin + 30, t.yMin, 0.05), 0xf07178);
    axis(new THREE.Vector3(t.xMin, t.yMin, 0.05), new THREE.Vector3(t.xMin, t.yMin + 30, 0.05), 0x7fd962);
    axis(new THREE.Vector3(t.xMin, t.yMin, 0.05), new THREE.Vector3(t.xMin, t.yMin, 30), 0x3d9cf0);
    for (const [txt, x, y, z, col] of [
      ['X', t.xMin + 34, t.yMin, 0, '#f07178'],
      ['Y', t.xMin, t.yMin + 34, 0, '#7fd962'],
      ['Z', t.xMin, t.yMin, 34, '#3d9cf0'],
      ['front', (t.xMin + t.xMax) / 2, t.yMin - 8, 0, '#6b7c90'],
    ] as const) {
      const cv = document.createElement('canvas');
      cv.width = 128;
      cv.height = 64;
      const g2 = cv.getContext('2d')!;
      g2.fillStyle = col;
      g2.font = '600 40px IBM Plex Sans, sans-serif';
      g2.textAlign = 'center';
      g2.textBaseline = 'middle';
      g2.fillText(txt, 64, 32);
      const sp = new THREE.Sprite(new THREE.SpriteMaterial({ map: new THREE.CanvasTexture(cv), depthTest: false }));
      sp.scale.set(txt.length > 1 ? 16 : 8, txt.length > 1 ? 8 : 4, 1);
      sp.position.set(x, y, z);
      c.bed.add(sp);
    }
    c.render();
  }, [profile]);

  // ---------- toolpath buffers
  const { data } = props;
  useEffect(() => {
    const c = ctxRef.current;
    if (!c) return;
    if (c.paths) {
      c.scene.remove(c.paths.past, c.paths.current);
      c.paths.geoA.dispose();
      c.paths.geoB.dispose();
      c.paths.matA.dispose();
      c.paths.matB.dispose();
      c.paths = null;
    }
    if (!data) {
      c.render();
      return;
    }
    const tp = data.toolpath;
    const n = tp.count;
    const col = new Uint8Array(n * 6);
    const kind = new Uint8Array(n * 2);
    const feat = new Uint8Array(n * 2);
    const featRgb = data.featureNames.map((f, i) => new THREE.Color(featureColor(f, i)));
    const kindRgb = KIND_COLORS.map((h) => (h ? new THREE.Color(h) : null));
    for (let s = 0; s < n; s++) {
      const k = tp.kind[s];
      const cc = k === 0 ? featRgb[tp.feature[s]] ?? featRgb[0] : kindRgb[k]!;
      const r = Math.round(cc.r * 255);
      const g = Math.round(cc.g * 255);
      const b = Math.round(cc.b * 255);
      col[s * 6] = r;
      col[s * 6 + 1] = g;
      col[s * 6 + 2] = b;
      col[s * 6 + 3] = r;
      col[s * 6 + 4] = g;
      col[s * 6 + 5] = b;
      kind[s * 2] = kind[s * 2 + 1] = k;
      feat[s * 2] = feat[s * 2 + 1] = tp.feature[s];
    }
    const aPos = new THREE.BufferAttribute(tp.pos, 3);
    const aCol = new THREE.BufferAttribute(col, 3, true);
    const aKind = new THREE.BufferAttribute(kind, 1);
    const aFeat = new THREE.BufferAttribute(feat, 1);
    const mk = () => {
      const g = new THREE.BufferGeometry();
      g.setAttribute('position', aPos);
      g.setAttribute('tcolor', aCol);
      g.setAttribute('kind', aKind);
      g.setAttribute('feature', aFeat);
      g.boundingSphere = new THREE.Sphere(new THREE.Vector3(150, 150, 0), 1e4);
      return g;
    };
    const geoA = mk();
    const geoB = mk();
    const matA = makeMaterial();
    const matB = makeMaterial();
    const past = new THREE.LineSegments(geoA, matA);
    const current = new THREE.LineSegments(geoB, matB);
    past.frustumCulled = false;
    current.frustumCulled = false;
    c.scene.add(past, current);
    c.paths = { past, current, geoA, geoB, matA, matB };
    c.render();
  }, [data]);

  // ---------- ranges and filters
  const { layerIndex, singleLayer, kindVis, featureVis, compare, playhead } = props;
  useEffect(() => {
    const c = ctxRef.current;
    if (!c || !c.paths || !data || !data.layers.length) return;
    const L = data.layers[Math.max(0, Math.min(data.layers.length - 1, layerIndex))];
    const start = L.segStart;
    const end = playhead !== null ? Math.max(start, Math.min(L.segEnd, playhead)) : L.segEnd;
    c.paths.geoA.setDrawRange(0, start * 2);
    c.paths.geoB.setDrawRange(start * 2, (end - start) * 2);
    c.paths.past.visible = !singleLayer;
    const overlay = compare === 'overlay';
    const uA = c.paths.matA.uniforms;
    const uB = c.paths.matB.uniforms;
    uA.kindVis.value = [kindVis[0] ? 1 : 0, 0, 0, 0, 0];
    uB.kindVis.value = kindVis.map((v) => (v ? 1 : 0));
    const fv = new Array(32).fill(1).map((_, i) => (featureVis[i] === false ? 0 : 1));
    uA.featVis.value = fv;
    uB.featVis.value = fv;
    uA.dim.value = overlay ? 0.28 : 0.5;
    uB.dim.value = overlay ? 0.45 : 1;
    c.render();
  }, [data, layerIndex, singleLayer, kindVis, featureVis, compare, playhead]);

  // ---------- head marker (playback)
  const { headPos } = props;
  useEffect(() => {
    const c = ctxRef.current;
    if (!c) return;
    if (!headPos) c.head.visible = false;
    else {
      c.head.position.set(headPos[0], headPos[1], headPos[2] + 2.5);
      c.head.visible = true;
    }
    c.render();
  }, [headPos]);

  // ---------- occupancy texture
  const { occupancy, showOccupancy } = props;
  useEffect(() => {
    const c = ctxRef.current;
    if (!c) return;
    if (c.occ) {
      c.scene.remove(c.occ);
      disposeGroup(c.occ);
      c.occ.geometry.dispose();
      (c.occ.material as THREE.MeshBasicMaterial).map?.dispose();
      (c.occ.material as THREE.Material).dispose();
      c.occ = null;
    }
    if (occupancy && showOccupancy) {
      const tex = new THREE.DataTexture(new Uint8Array(occupancy.rgba.buffer.slice(0)), occupancy.w, occupancy.h, THREE.RGBAFormat);
      tex.magFilter = THREE.NearestFilter;
      tex.minFilter = THREE.LinearFilter;
      tex.needsUpdate = true;
      const W = occupancy.w * occupancy.res;
      const H = occupancy.h * occupancy.res;
      const geo = new THREE.PlaneGeometry(W, H);
      const uv = geo.attributes.uv as THREE.BufferAttribute;
      for (let i = 0; i < uv.count; i++) uv.setY(i, 1 - uv.getY(i)); // image rows are top-first
      const mesh = new THREE.Mesh(geo, new THREE.MeshBasicMaterial({ map: tex, transparent: true, depthWrite: false }));
      mesh.position.set(occupancy.x0 + W / 2, occupancy.y0 + H / 2, 0.005);
      mesh.renderOrder = -1;
      c.scene.add(mesh);
      c.occ = mesh;
    }
    c.render();
  }, [occupancy, showOccupancy]);

  // ---------- park marker, candidates, routes, retracts
  const { park, parkZ, candidates, routes, activeCapture, showRetracts } = props;
  useEffect(() => {
    const c = ctxRef.current;
    if (!c) return;
    disposeGroup(c.marker);
    disposeGroup(c.overlay);
    if (park) {
      const color = park.ok ? 0x4fd1c5 : 0xff3b3b;
      const z = Math.max(parkZ, 2);
      const lg = new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(park.x, park.y, 0), new THREE.Vector3(park.x, park.y, z + 8)]);
      c.marker.add(new THREE.Line(lg, new THREE.LineBasicMaterial({ color })));
      const cone = new THREE.Mesh(new THREE.ConeGeometry(2.2, 6, 20), new THREE.MeshBasicMaterial({ color }));
      cone.rotation.x = -Math.PI / 2;
      cone.position.set(park.x, park.y, z + 3);
      c.marker.add(cone);
      const h = profile.head;
      const env = new THREE.BufferGeometry().setFromPoints([
        new THREE.Vector3(park.x - h.left, park.y - h.front, z),
        new THREE.Vector3(park.x + h.right, park.y - h.front, z),
        new THREE.Vector3(park.x + h.right, park.y + h.back, z),
        new THREE.Vector3(park.x - h.left, park.y + h.back, z),
        new THREE.Vector3(park.x - h.left, park.y - h.front, z),
      ]);
      const el = new THREE.Line(env, new THREE.LineDashedMaterial({ color, dashSize: 2, gapSize: 2 }));
      el.computeLineDistances();
      c.marker.add(el);
      const ring = new THREE.Mesh(new THREE.RingGeometry(2.6, 3.4, 32), new THREE.MeshBasicMaterial({ color, transparent: true, opacity: 0.8, depthWrite: false }));
      ring.position.set(park.x, park.y, 0.06);
      c.marker.add(ring);
    }
    if (candidates.length) {
      const pts = candidates.map((q) => new THREE.Vector3(q.x, q.y, 0.08));
      c.marker.add(new THREE.Points(new THREE.BufferGeometry().setFromPoints(pts), new THREE.PointsMaterial({ color: 0xe7eef7, size: 5, sizeAttenuation: false })));
    }
    if (compare !== 'original' && data) {
      const pos: number[] = [];
      const colr: number[] = [];
      const dwell: number[] = [];
      const curLayer = data.layers[layerIndex]?.number ?? 0;
      for (const r of routes) {
        if (singleLayer ? r.layer !== curLayer : r.layer > curLayer) continue;
        const active = r.layer === activeCapture || r.layer === curLayer;
        for (const sgm of r.segments) {
          const cc = new THREE.Color(r.ok ? ROUTE_COLORS[sgm.kind] : ROUTE_COLORS.invalid);
          if (!active) cc.multiplyScalar(0.45);
          pos.push(...sgm.from, ...sgm.to);
          colr.push(cc.r, cc.g, cc.b, cc.r, cc.g, cc.b);
        }
        if (r.dwell && active) dwell.push(...r.dwell);
      }
      if (pos.length) {
        const g = new THREE.BufferGeometry();
        g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
        g.setAttribute('color', new THREE.Float32BufferAttribute(colr, 3));
        const ls = new THREE.LineSegments(g, new THREE.LineBasicMaterial({ vertexColors: true }));
        ls.renderOrder = 2;
        c.overlay.add(ls);
      }
      if (dwell.length) {
        const g = new THREE.BufferGeometry();
        g.setAttribute('position', new THREE.Float32BufferAttribute(dwell, 3));
        c.overlay.add(new THREE.Points(g, new THREE.PointsMaterial({ color: 0xffffff, size: 9, sizeAttenuation: false })));
      }
    }
    if (showRetracts && data && data.layers.length) {
      const L = data.layers[layerIndex];
      if (L) {
        const ret: number[] = [];
        const prime: number[] = [];
        for (let i = L.retStart; i < L.retEnd; i++) (data.retracts.type[i] === 0 ? ret : prime).push(data.retracts.pos[i * 3], data.retracts.pos[i * 3 + 1], data.retracts.pos[i * 3 + 2]);
        if (ret.length) {
          const g = new THREE.BufferGeometry();
          g.setAttribute('position', new THREE.Float32BufferAttribute(ret, 3));
          c.overlay.add(new THREE.Points(g, new THREE.PointsMaterial({ color: 0xff5f5f, size: 4, sizeAttenuation: false })));
        }
        if (prime.length) {
          const g = new THREE.BufferGeometry();
          g.setAttribute('position', new THREE.Float32BufferAttribute(prime, 3));
          c.overlay.add(new THREE.Points(g, new THREE.PointsMaterial({ color: 0x7fd962, size: 4, sizeAttenuation: false })));
        }
      }
    }
    c.render();
  }, [park, parkZ, candidates, routes, activeCapture, compare, data, layerIndex, singleLayer, showRetracts, profile]);

  // ---------- selected segment highlight
  const { selectedSegment } = props;
  useEffect(() => {
    const c = ctxRef.current;
    if (!c) return;
    const g = new THREE.BufferGeometry();
    if (data && selectedSegment !== null && selectedSegment < data.toolpath.count) {
      const p = data.toolpath.pos;
      const o = selectedSegment * 6;
      g.setAttribute('position', new THREE.Float32BufferAttribute([p[o], p[o + 1], p[o + 2], p[o + 3], p[o + 4], p[o + 5]], 3));
    }
    c.sel.geometry.dispose();
    c.sel.geometry = g;
    c.render();
  }, [data, selectedSegment]);

  // ---------- camera
  const { camera: cam } = props;
  useEffect(() => {
    const c = ctxRef.current;
    if (!c) return;
    const t = profile.travel;
    let min = new THREE.Vector3(t.xMin, t.yMin, 0);
    let max = new THREE.Vector3(t.xMax, t.yMax, 20);
    const bb = data?.layers.length ? data.toolpath : null;
    if (bb && data) {
      const b = new THREE.Box3();
      const p = data.toolpath.pos;
      // sample deposits for bbox (cheap)
      const step = Math.max(1, Math.floor(data.toolpath.count / 50000));
      for (let s = 0; s < data.toolpath.count; s += step) if (data.toolpath.kind[s] === 0) b.expandByPoint(new THREE.Vector3(p[s * 6 + 3], p[s * 6 + 4], p[s * 6 + 5]));
      if (!b.isEmpty()) {
        min = b.min.clone().min(new THREE.Vector3(t.xMin, t.yMin, 0));
        max = b.max.clone().max(new THREE.Vector3(t.xMax, t.yMax, b.max.z));
      }
    }
    const center = min.clone().add(max).multiplyScalar(0.5);
    center.z = Math.min(center.z, (max.z - min.z) / 2);
    const radius = min.distanceTo(max) / 2;
    const dist = (radius / Math.sin((c.camera.fov * Math.PI) / 360)) * 0.95;
    const dir =
      cam.preset === 'top'
        ? new THREE.Vector3(0, -0.001, 1)
        : cam.preset === 'front'
          ? new THREE.Vector3(0, -1, 0.18)
          : cam.preset === 'side'
            ? new THREE.Vector3(1, 0, 0.18)
            : new THREE.Vector3(-0.55, -1, 0.85);
    dir.normalize();
    c.controls.target.copy(center);
    c.camera.position.copy(center.clone().add(dir.multiplyScalar(dist)));
    c.camera.near = Math.max(0.1, dist / 200);
    c.camera.far = dist * 20;
    c.camera.updateProjectionMatrix();
    c.controls.update();
    c.render();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cam.nonce, cam.preset, data]);

  return (
    <div className="tl-viewport" ref={hostRef} style={{ cursor: props.pickMode ? 'crosshair' : undefined }}>
      {glError && <div className="tl-glerror">{glError}</div>}
    </div>
  );
}

/** Screen-space nearest segment of the current layer (or a parking route). */
function pickAt(px: number, py: number, w: number, h: number, camera: THREE.Camera, p: Props): PickResult | null {
  const v = new THREE.Vector3();
  const proj = (x: number, y: number, z: number): [number, number, boolean] => {
    v.set(x, y, z).project(camera);
    return [((v.x + 1) / 2) * w, ((1 - v.y) / 2) * h, v.z < 1 && v.z > -1];
  };
  const segDist = (ax: number, ay: number, bx: number, by: number) => {
    const dx = bx - ax;
    const dy = by - ay;
    const l2 = dx * dx + dy * dy;
    let t = l2 > 0 ? ((px - ax) * dx + (py - ay) * dy) / l2 : 0;
    t = Math.max(0, Math.min(1, t));
    return Math.hypot(px - (ax + t * dx), py - (ay + t * dy));
  };
  let best: PickResult | null = null;
  let bd = 7;
  if (p.compare !== 'original') {
    const cur = p.data?.layers[p.layerIndex]?.number ?? 0;
    for (const r of p.routes) {
      if (p.singleLayer ? r.layer !== cur : r.layer > cur) continue;
      for (const s of r.segments) {
        const a = proj(...s.from);
        const b = proj(...s.to);
        if (!a[2] || !b[2]) continue;
        const d = segDist(a[0], a[1], b[0], b[1]);
        if (d < bd) {
          bd = d;
          best = { type: 'route', layer: r.layer, kind: s.kind, from: s.from, to: s.to };
        }
      }
    }
  }
  const data = p.data;
  if (data && data.layers.length) {
    const L = data.layers[p.layerIndex];
    const tp = data.toolpath;
    const end = p.playhead !== null ? Math.min(L.segEnd, p.playhead) : L.segEnd;
    for (let s = L.segStart; s < end; s++) {
      const k = tp.kind[s];
      if (!p.kindVis[k]) continue;
      if (k === 0 && p.featureVis[tp.feature[s]] === false) continue;
      const o = s * 6;
      const a = proj(tp.pos[o], tp.pos[o + 1], tp.pos[o + 2]);
      const b = proj(tp.pos[o + 3], tp.pos[o + 4], tp.pos[o + 5]);
      if (!a[2] || !b[2]) continue;
      const d = segDist(a[0], a[1], b[0], b[1]);
      if (d < bd) {
        bd = d;
        best = { type: 'segment', index: s };
      }
    }
  }
  return best;
}
