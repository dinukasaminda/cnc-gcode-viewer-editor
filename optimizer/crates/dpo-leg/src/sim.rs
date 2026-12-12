//! Replays one gait cycle through the leg: inverse kinematics, knee drive,
//! joint loads (foot reaction, link weights, joint inertia), servo torque and
//! speed against the servo's torque–speed line, and link / pin stresses.
use serde::{Deserialize, Serialize};

use crate::gait::{speed_mm_s, trajectory, GaitSpec, Mode};
use crate::model::{
    inverse_kinematics, pose_from_angles, sin_d, transmission, Design, KneeDrive, KGF_N,
};

/// Limits and allowables the cycle is checked against.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub safety_factor: f64,
    pub struct_safety_factor: f64,
    pub allowable_stress_mpa: f64,
    pub allowable_bearing_mpa: f64,
    pub hip_min_deg: f64,
    pub hip_max_deg: f64,
    pub bend_min_deg: f64,
    pub bend_max_deg: f64,
    pub mu_min_deg: f64,
    pub mu_max_deg: f64,
    pub reach_margin_mm: f64,
    /// Usable hip servo travel (min of its rotation limit and safe travel), °.
    pub hip_travel_limit_deg: f64,
    /// Usable knee servo travel (min of its rotation limit and safe travel), °.
    pub knee_travel_limit_deg: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServoSpec {
    pub stall_kg_cm: f64,
    /// No-load speed, seconds per 60°.
    pub speed_sec_per60: f64,
    /// Supply voltage (V) for the power estimate.
    #[serde(default = "default_voltage")]
    pub voltage_v: f64,
    /// Stall current (A); 0 = estimate 0.1 A per kg·cm of stall torque (1.5–5 A).
    #[serde(default)]
    pub stall_current_a: f64,
}

fn default_voltage() -> f64 {
    6.0
}

impl ServoSpec {
    pub fn stall_current(&self) -> f64 {
        if self.stall_current_a > 0.0 {
            self.stall_current_a
        } else {
            (0.1 * self.stall_kg_cm).clamp(1.5, 5.0)
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimSample {
    pub t: f64,
    pub foot: [f64; 2],
    pub knee: [f64; 2],
    pub stance: bool,
    pub load_kgf: f64,
    pub theta2: f64,
    pub phi: f64,
    pub alpha: Option<f64>,
    /// Servo torques (kg·cm, magnitude, no safety factor) and speeds (°/s).
    pub hip_kg_cm: f64,
    pub knee_kg_cm: f64,
    pub hip_deg_s: f64,
    pub knee_deg_s: f64,
    /// Margins ≥ 1 pass: available / (SF × required).
    pub hip_margin: f64,
    pub knee_margin: f64,
    pub link_margin: f64,
    pub pin_margin: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Violations {
    /// Foot targets out of reach (mm, summed).
    pub reach_mm: f64,
    /// Hip / knee-bend joint limits exceeded (°, summed).
    pub joint_deg: f64,
    /// Transmission angle outside the μ window (°, summed).
    pub mu_deg: f64,
    /// Servo travel over the limit (°).
    pub travel_deg: f64,
    /// Poses where the linkage cannot assemble.
    pub assembly: usize,
}

impl Violations {
    pub fn total(&self) -> f64 {
        self.reach_mm + self.joint_deg + self.mu_deg + self.travel_deg + 50.0 * self.assembly as f64
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimReport {
    pub mode: Mode,
    pub dt: f64,
    pub samples: Vec<SimSample>,
    pub violations: Violations,
    pub min_hip_margin: f64,
    pub min_knee_margin: f64,
    pub min_link_margin: f64,
    pub min_pin_margin: f64,
    pub peak_hip_kg_cm: f64,
    pub peak_knee_kg_cm: f64,
    pub peak_hip_deg_s: f64,
    pub peak_knee_deg_s: f64,
    pub hip_travel_deg: f64,
    pub knee_travel_deg: f64,
    pub peak_link_mpa: f64,
    pub peak_pin_mpa: f64,
    /// Thigh + shin mass (g) after scaling with their dimensions.
    pub link_mass_g: f64,
    /// Average electrical power of this leg's two servos over the cycle (W, estimate).
    pub avg_power_w: f64,
    /// Body speed over the ground (mm/s; 0 for stand / down).
    pub speed_mm_s: f64,
    pub passed: bool,
}

/// Rate of a periodic series by central differences (per second).
fn rate(v: &[f64], dt: f64) -> Vec<f64> {
    let n = v.len();
    (0..n)
        .map(|i| (v[(i + 1) % n] - v[(i + n - 1) % n]) / (2.0 * dt))
        .collect()
}

const MARGIN_CAP: f64 = 20.0;

fn margin(avail: f64, need: f64) -> f64 {
    if need <= 1e-9 {
        MARGIN_CAP
    } else {
        (avail / need).min(MARGIN_CAP)
    }
}

pub fn simulate(
    design: &Design,
    gait: &GaitSpec,
    limits: &Limits,
    servo: &ServoSpec,
    mode: Mode,
    samples: usize,
) -> SimReport {
    let d = design.effective();
    let (traj, dt) = trajectory(mode, gait, samples);
    let mut viol = Violations::default();
    let mut poses = Vec::with_capacity(traj.len());
    for s in &traj {
        let (t2, t3, out) = inverse_kinematics(&d, s.foot[0], s.foot[1], limits.reach_margin_mm);
        viol.reach_mm += out;
        let p = pose_from_angles(&d, t2, t3);
        viol.joint_deg += (limits.hip_min_deg - t2).max(0.0) + (t2 - limits.hip_max_deg).max(0.0);
        viol.joint_deg +=
            (limits.bend_min_deg - p.phi).max(0.0) + (p.phi - limits.bend_max_deg).max(0.0);
        if matches!(d.knee_drive, KneeDrive::Linkage | KneeDrive::Bellcrank) {
            match p.mu {
                Some(mu) => {
                    viol.mu_deg +=
                        (limits.mu_min_deg - mu).max(0.0) + (mu - limits.mu_max_deg).max(0.0)
                }
                None => viol.assembly += 1,
            }
        }
        poses.push(p);
    }
    let t2s: Vec<f64> = poses.iter().map(|p| p.theta2).collect();
    let t3s: Vec<f64> = poses.iter().map(|p| p.theta3).collect();
    // Unassembled poses reuse the last good α so rates stay finite (they are already penalised).
    let mut last = 0.0;
    let alphas: Vec<f64> = poses
        .iter()
        .map(|p| {
            if let Some(a) = p.alpha {
                last = a;
            }
            last
        })
        .collect();
    let w2 = rate(&t2s, dt);
    let w3 = rate(&t3s, dt);
    let wa = rate(&alphas, dt);
    let a2 = rate(&w2, dt);
    let a3 = rate(&w3, dt);
    let span = |v: &[f64]| {
        v.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
            - v.iter().cloned().fold(f64::INFINITY, f64::min)
    };
    let hip_travel = span(&t2s);
    let knee_travel = span(&alphas);
    viol.travel_deg += (hip_travel - limits.hip_travel_limit_deg).max(0.0)
        + (knee_travel - limits.knee_travel_limit_deg).max(0.0);

    let omega0 = 60.0 / servo.speed_sec_per60.max(0.01);
    let w = d.link_section_w_mm.max(0.1);
    let h = d.link_section_h_mm.max(0.1);
    let pin_area = (d.pin_diameter_mm * d.pin_contact_mm).max(0.01);
    let eta = d.eta_knee.max(0.05);
    let (_, belt_rk) = d.drive_radii();
    // Joint inertia (kg·m²): thigh rod + shin, foot and drive about the hip; shin + foot about the knee.
    let kg = |g: f64| g * 1e-3;
    let m2 = |mm: f64| mm * mm * 1e-6;
    let i_knee = kg(d.shin_mass_g) * m2(d.shin_mm) / 3.0 + kg(d.foot_mass_g) * m2(d.shin_mm);
    let mut out = Vec::with_capacity(traj.len());
    let (mut mh, mut mk, mut ml, mut mp) = (MARGIN_CAP, MARGIN_CAP, MARGIN_CAP, MARGIN_CAP);
    // DC motor power: copper loss V·I_s·(τ/τ_s)² plus mechanical τ·ω (both servos).
    let p_stall = servo.voltage_v.max(0.0) * servo.stall_current();
    let stall = servo.stall_kg_cm.max(1e-6);
    let joint_w = |kg_cm: f64, deg_s: f64| {
        p_stall * (kg_cm / stall).powi(2) + kg_cm * 0.0980665 * deg_s.to_radians()
    };
    let mut energy = 0.0;
    let (mut ph, mut pk, mut phs, mut pks, mut pl, mut pp) =
        (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for (i, (s, p)) in traj.iter().zip(&poses).enumerate() {
        let f = s.load_kgf;
        let xf = p.foot[0];
        let xk = p.knee[0];
        // Generalised loads on (θ2 with φ fixed, φ), kgf·mm: foot reaction up, link weights down.
        let mut q_h = -f * xf;
        let mut q_k = f * d.shin_mm * sin_d(p.theta3);
        let w_g = |g: f64| g * 1e-3; // grams → kgf
        let thigh_mid = xk / 2.0;
        let shin_mid = (xk + xf) / 2.0;
        q_h += w_g(d.thigh_mass_g) * thigh_mid
            + w_g(d.shin_mass_g) * shin_mid
            + w_g(d.foot_mass_g + d.drive_mass_g * 0.5) * xf;
        q_k += w_g(d.shin_mass_g) * (shin_mid - xk) + w_g(d.foot_mass_g) * (xf - xk);
        // Inertia (swing mostly): I·θ̈ in N·m → kgf·mm.
        let r_shin = (shin_mid * shin_mid + ((p.knee[1] + p.foot[1]) / 2.0).powi(2)).sqrt();
        let r_foot = xf.hypot(p.foot[1]);
        let i_hip = kg(d.thigh_mass_g) * m2(d.thigh_mm) / 3.0
            + kg(d.shin_mass_g) * (m2(d.shin_mm) / 12.0 + m2(r_shin))
            + kg(d.foot_mass_g + d.drive_mass_g) * m2(r_foot);
        let to_kgfmm = |nm: f64| nm * 1000.0 / KGF_N;
        q_h -= to_kgfmm(i_hip * a2[i].to_radians());
        q_k -= to_kgfmm(i_knee * a3[i].to_radians());
        let (ka, kh) = transmission(&d, p).unwrap_or((1.0, 0.0));
        let hip_t = (q_h + kh * q_k).abs() / 10.0;
        let knee_t = (ka * q_k).abs() / eta / 10.0;
        let hip_w = w2[i].abs();
        let knee_w = wa[i].abs();
        // Torque–speed line; above the no-load speed the servo has nothing left.
        let avail = |omega: f64| (servo.stall_kg_cm * (1.0 - omega / omega0)).max(0.0);
        let hm = margin(avail(hip_w), limits.safety_factor * hip_t);
        let km = margin(avail(knee_w), limits.safety_factor * knee_t);
        // Bending at the hip end of the thigh and the knee end of the shin (foot reaction).
        let m_thigh = (f * xf).abs() * KGF_N;
        let m_shin = (f * (xf - xk)).abs() * KGF_N;
        let sigma = 6.0 * m_thigh.max(m_shin) / (w * h * h);
        let lm = margin(
            limits.allowable_stress_mpa,
            limits.struct_safety_factor * sigma,
        );
        let drive_n = match d.knee_drive {
            // Bell crank: lower rod at the worst transmission angle (conservative).
            KneeDrive::Linkage | KneeDrive::Bellcrank => {
                q_k.abs() * KGF_N / (d.lever_mm * p.mu.map(|m| sin_d(m).max(1e-3)).unwrap_or(1e-3))
            }
            KneeDrive::Belt => q_k.abs() * KGF_N / belt_rk.max(0.1),
            KneeDrive::Direct => 0.0,
        };
        let pin_p = (f * KGF_N + drive_n) / pin_area;
        let pm = margin(
            limits.allowable_bearing_mpa,
            limits.struct_safety_factor * pin_p,
        );
        mh = mh.min(hm);
        mk = mk.min(km);
        ml = ml.min(lm);
        mp = mp.min(pm);
        ph = ph.max(hip_t);
        pk = pk.max(knee_t);
        phs = phs.max(hip_w);
        pks = pks.max(knee_w);
        pl = pl.max(sigma);
        pp = pp.max(pin_p);
        energy += joint_w(hip_t, hip_w) + joint_w(knee_t, knee_w);
        out.push(SimSample {
            t: s.t,
            foot: p.foot,
            knee: p.knee,
            stance: s.stance,
            load_kgf: f,
            theta2: p.theta2,
            phi: p.phi,
            alpha: p.alpha,
            hip_kg_cm: hip_t,
            knee_kg_cm: knee_t,
            hip_deg_s: hip_w,
            knee_deg_s: knee_w,
            hip_margin: hm,
            knee_margin: km,
            link_margin: lm,
            pin_margin: pm,
        });
    }
    let passed = viol.total() < 1e-6 && mh >= 1.0 && mk >= 1.0 && ml >= 1.0 && mp >= 1.0;
    SimReport {
        mode,
        dt,
        samples: out,
        violations: viol,
        min_hip_margin: mh,
        min_knee_margin: mk,
        min_link_margin: ml,
        min_pin_margin: mp,
        peak_hip_kg_cm: ph,
        peak_knee_kg_cm: pk,
        peak_hip_deg_s: phs,
        peak_knee_deg_s: pks,
        hip_travel_deg: hip_travel,
        knee_travel_deg: knee_travel,
        peak_link_mpa: pl,
        peak_pin_mpa: pp,
        link_mass_g: d.thigh_mass_g + d.shin_mass_g,
        avg_power_w: energy / traj.len().max(1) as f64,
        speed_mm_s: speed_mm_s(mode, gait),
        passed,
    }
}
