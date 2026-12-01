import { useEffect, useRef, useState } from 'react';
import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import type { HirthParameters, MeshData, PreviewMode } from '../../core/hirth/types';

export type ViewPreset = 'iso' | 'top' | 'front';

export interface CouplingPose {
  /** Axial separation of the upper half (mm, ≥ 0). */
  lift: number;
  /** Relative angle from the nominal mating phase (rad). */
  angle: number;
}

interface Props {
  mesh: MeshData | null;
  params: HirthParameters | null;
  mode: PreviewMode;
  pose: CouplingPose;
  /** Lift used while rotating between positions (never rotate through engaged teeth). */
  releaseTravel: number;
  wireframe: boolean;
  section: boolean;
  showBolt: boolean;
  /** Increment to re-fit the camera. */
  fitKey: number;
  view: { preset: ViewPreset; key: number };
  /** Reports the pose actually shown (during staged animation). */
  onPoseShown?: (pose: CouplingPose) => void;
}

const LOWER_COLOR = 0xc9d3de;
const UPPER_COLOR = 0xe0a050;
const SECTION_COLOR = 0x5b2f2f;

/** Stage the animation: lift → rotate → reseat. */
function nextPose(cur: CouplingPose, target: CouplingPose, release: number, dt: number): CouplingPose {
  const liftSpeed = Math.max(4, release * 4); // mm/s
  const rotSpeed = Math.PI * 0.6; // rad/s
  const step = (from: number, to: number, speed: number) => {
    const d = to - from;
    const max = speed * dt;
    return Math.abs(d) <= max ? to : from + Math.sign(d) * max;
  };
  const needsRotate = Math.abs(target.angle - cur.angle) > 1e-9;
  if (needsRotate) {
    const safeLift = Math.max(release, target.lift);
    if (cur.lift < safeLift - 1e-9) return { lift: step(cur.lift, safeLift, liftSpeed), angle: cur.angle };
    return { lift: cur.lift, angle: step(cur.angle, target.angle, rotSpeed) };
  }
  return { lift: step(cur.lift, target.lift, liftSpeed), angle: cur.angle };
}

export function CouplingViewport({
  mesh,
  params,
  mode,
  pose,
  releaseTravel,
  wireframe,
  section,
  showBolt,
  fitKey,
  view,
  onPoseShown,
}: Props) {
  const hostRef = useRef<HTMLDivElement>(null);
  const [glError, setGlError] = useState<string | null>(null);
  const ctx = useRef<{
    renderer: THREE.WebGLRenderer;
    scene: THREE.Scene;
    camera: THREE.PerspectiveCamera;
    controls: OrbitControls;
    lower: THREE.Group;
    upper: THREE.Group;
    upperPivot: THREE.Group;
    bolt: THREE.Mesh;
    grid: THREE.Group;
    mats: {
      lower: THREE.MeshStandardMaterial;
      upper: THREE.MeshStandardMaterial;
      back: THREE.MeshBasicMaterial;
      bolt: THREE.MeshStandardMaterial;
    };
    clip: THREE.Plane;
    geometry: THREE.BufferGeometry | null;
    shown: CouplingPose;
    target: CouplingPose;
    release: number;
    params: HirthParameters | null;
    raf: number;
    last: number;
    onPoseShown?: (pose: CouplingPose) => void;
    applyPose: () => void;
  } | null>(null);

  // ---------- one-time scene setup ----------
  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({ antialias: true });
    } catch {
      setGlError('WebGL is not available, so the 3D preview cannot be shown. All dimensions are still calculated.');
      return;
    }
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.localClippingEnabled = true;
    renderer.setClearColor(0x0b0f14);
    host.appendChild(renderer.domElement);
    const onLost = (e: Event) => {
      e.preventDefault();
      setGlError('The WebGL context was lost. Switch tools and back, or reload, to restore the preview.');
    };
    renderer.domElement.addEventListener('webglcontextlost', onLost);

    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(40, 1, 0.1, 5000);
    camera.up.set(0, 0, 1);
    camera.position.set(60, -80, 60);
    const controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = true;
    controls.dampingFactor = 0.12;

    scene.add(new THREE.HemisphereLight(0xdfe8f5, 0x1a2230, 0.9));
    const key = new THREE.DirectionalLight(0xffffff, 1.6);
    key.position.set(40, -60, 120);
    scene.add(key);
    const rim = new THREE.DirectionalLight(0x9fc6ff, 0.6);
    rim.position.set(-80, 70, 30);
    scene.add(rim);
    scene.add(new THREE.AmbientLight(0xffffff, 0.15));

    const clip = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
    const mats = {
      lower: new THREE.MeshStandardMaterial({ color: LOWER_COLOR, roughness: 0.55, metalness: 0.05, flatShading: true, side: THREE.FrontSide }),
      upper: new THREE.MeshStandardMaterial({ color: UPPER_COLOR, roughness: 0.5, metalness: 0.05, flatShading: true, side: THREE.FrontSide }),
      back: new THREE.MeshBasicMaterial({ color: SECTION_COLOR, side: THREE.BackSide }),
      bolt: new THREE.MeshStandardMaterial({ color: 0x8d99a8, roughness: 0.35, metalness: 0.7, transparent: true, opacity: 0.55 }),
    };

    const lower = new THREE.Group();
    const upperPivot = new THREE.Group(); // rotation about Z + lift
    const upper = new THREE.Group(); // flip about X
    upperPivot.add(upper);
    scene.add(lower, upperPivot);

    const bolt = new THREE.Mesh(new THREE.CylinderGeometry(1, 1, 1, 32), mats.bolt);
    bolt.rotation.x = Math.PI / 2; // cylinder axis → Z
    bolt.visible = false;
    scene.add(bolt);

    const grid = new THREE.Group();
    scene.add(grid);

    const c = {
      renderer,
      scene,
      camera,
      controls,
      lower,
      upper,
      upperPivot,
      bolt,
      grid,
      mats,
      clip,
      geometry: null as THREE.BufferGeometry | null,
      shown: { lift: 0, angle: 0 },
      target: { lift: 0, angle: 0 },
      release: 2,
      params: null as HirthParameters | null,
      raf: 0,
      last: performance.now(),
      onPoseShown: undefined as ((pose: CouplingPose) => void) | undefined,
      applyPose: () => {},
    };
    ctx.current = c;

    const resize = () => {
      const w = host.clientWidth || 1;
      const h = host.clientHeight || 1;
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
    };
    const ro = new ResizeObserver(resize);
    ro.observe(host);
    resize();

    c.applyPose = () => {
      const p = c.params;
      if (!p) return;
      const P = (2 * Math.PI) / p.toothCount;
      // Upper = T(z) · Rz(P/2 + angle) · Rx(π)
      c.upperPivot.rotation.set(0, 0, P / 2 + c.shown.angle);
      c.upperPivot.position.set(0, 0, 2 * p.bodyThickness - p.toothDepth + c.shown.lift);
    };

    const tick = (now: number) => {
      c.raf = requestAnimationFrame(tick);
      const dt = Math.min(0.05, (now - c.last) / 1000);
      c.last = now;
      const t = c.target;
      if (c.shown.lift !== t.lift || c.shown.angle !== t.angle) {
        c.shown = nextPose(c.shown, t, c.release, dt);
        c.applyPose();
        c.onPoseShown?.(c.shown);
      }
      controls.update();
      renderer.render(scene, camera);
    };
    c.raf = requestAnimationFrame(tick);

    return () => {
      cancelAnimationFrame(c.raf);
      ro.disconnect();
      controls.dispose();
      renderer.domElement.removeEventListener('webglcontextlost', onLost);
      bolt.geometry.dispose();
      Object.values(mats).forEach((m) => m.dispose());
      c.geometry?.dispose();
      grid.traverse((o) => {
        const g = (o as THREE.LineSegments).geometry;
        const m = (o as THREE.LineSegments).material as THREE.Material | undefined;
        g?.dispose();
        m?.dispose();
      });
      renderer.dispose();
      renderer.domElement.remove();
      ctx.current = null;
    };
  }, []);

  const applyPose = () => ctx.current?.applyPose();

  // ---------- geometry (rebuilt only when the mesh changes) ----------
  useEffect(() => {
    const c = ctx.current;
    if (!c || !mesh) return;
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(mesh.positions, 3));
    g.setIndex(new THREE.BufferAttribute(mesh.indices, 1));
    g.computeVertexNormals();
    g.computeBoundingBox();
    g.computeBoundingSphere();
    const build = (group: THREE.Group, mat: THREE.Material) => {
      group.clear();
      group.add(new THREE.Mesh(g, mat));
      const back = new THREE.Mesh(g, c.mats.back);
      back.name = 'section-back';
      group.add(back);
    };
    build(c.lower, c.mats.lower);
    build(c.upper, c.mats.upper);
    c.upper.rotation.set(Math.PI, 0, 0);
    c.geometry?.dispose();
    c.geometry = g;
  }, [mesh]);

  // ---------- params-dependent helpers (grid, bolt size) ----------
  useEffect(() => {
    const c = ctx.current;
    if (!c || !params) return;
    c.params = params;
    // Grid: 1 mm minor / 10 mm major on the XY plane.
    c.grid.traverse((o) => {
      (o as THREE.LineSegments).geometry?.dispose();
      ((o as THREE.LineSegments).material as THREE.Material | undefined)?.dispose();
    });
    c.grid.clear();
    const half = Math.ceil((params.outerDiameter / 2 + 10) / 10) * 10;
    const minor = new THREE.GridHelper(half * 2, half * 2, 0x1b2532, 0x16202b);
    const major = new THREE.GridHelper(half * 2, (half * 2) / 10, 0x3a4c63, 0x2a394b);
    for (const gh of [minor, major]) {
      gh.rotation.x = Math.PI / 2; // XZ → XY
      gh.position.z = -0.01;
      c.grid.add(gh);
    }
    const axes = new THREE.AxesHelper(half * 0.35);
    c.grid.add(axes);
    applyPose();
  }, [params]);

  // ---------- pose / mode ----------
  useEffect(() => {
    const c = ctx.current;
    if (!c) return;
    c.release = releaseTravel;
    c.onPoseShown = onPoseShown;
    c.upperPivot.visible = mode !== 'single';
    c.target = { ...pose };
    // Pure axial moves (lift slider) follow the input directly; any rotation
    // still goes through the staged lift → rotate → reseat animation.
    const pureLift = Math.abs(pose.angle - c.shown.angle) < 1e-9;
    if (mode === 'single' || pureLift) {
      c.shown = { ...pose };
      applyPose();
    }
  }, [mode, pose, releaseTravel, onPoseShown]);

  // ---------- bolt (schematic only) ----------
  useEffect(() => {
    const c = ctx.current;
    if (!c || !params) return;
    const visible = showBolt && mode !== 'single';
    c.bolt.visible = visible;
    if (!visible) return;
    const len = 2 * params.bodyThickness + Math.max(pose.lift, releaseTravel) + 12;
    const r = params.boltDiameter / 2;
    c.bolt.scale.set(r, len, r);
    c.bolt.position.set(0, 0, len / 2 - 6);
  }, [showBolt, mode, params, pose.lift, releaseTravel]);

  // ---------- material toggles ----------
  useEffect(() => {
    const c = ctx.current;
    if (!c) return;
    const planes = section ? [c.clip] : [];
    for (const m of [c.mats.lower, c.mats.upper, c.mats.back, c.mats.bolt]) {
      m.clippingPlanes = planes;
      m.needsUpdate = true;
    }
    c.mats.lower.wireframe = wireframe;
    c.mats.upper.wireframe = wireframe;
    c.scene.traverse((o) => {
      if (o.name === 'section-back') o.visible = section && !wireframe;
    });
  }, [section, wireframe, mesh]);

  // ---------- camera fit / views ----------
  const fit = (preset: ViewPreset) => {
    const c = ctx.current;
    if (!c || !params) return;
    const height = mode === 'single' ? params.bodyThickness : 2 * params.bodyThickness + pose.lift;
    const target = new THREE.Vector3(0, 0, height / 2);
    const radius = Math.hypot(params.outerDiameter / 2, height / 2) * 1.4;
    const dist = radius / Math.sin(THREE.MathUtils.degToRad(c.camera.fov / 2)) * 1.05;
    const dir =
      preset === 'top'
        ? new THREE.Vector3(0, -0.0001, 1)
        : preset === 'front'
          ? new THREE.Vector3(0, -1, 0)
          : new THREE.Vector3(0.75, -1, 0.85);
    dir.normalize();
    c.camera.position.copy(target).addScaledVector(dir, dist);
    c.camera.near = Math.max(0.05, dist / 200);
    c.camera.far = dist * 50;
    c.camera.updateProjectionMatrix();
    c.controls.target.copy(target);
    c.controls.update();
  };

  useEffect(() => {
    fit('iso');
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fitKey, params?.outerDiameter == null]);

  useEffect(() => {
    if (view.key > 0) fit(view.preset);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view.key]);

  return (
    <div className="hirth-viewport" ref={hostRef}>
      {glError && <div className="viewport-empty">{glError}</div>}
    </div>
  );
}
