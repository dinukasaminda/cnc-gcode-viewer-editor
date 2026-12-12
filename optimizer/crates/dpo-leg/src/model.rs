//! Leg inputs and kinematics: a port of `src/core/robotLeg/model.ts`
//! (`effective`, `poseFromAngles`, `theta3FromServos`, `inverseKinematics`,
//! `transmission`) so the simulator and the UI agree on every pose.
use serde::{Deserialize, Serialize};

pub type Vec2 = [f64; 2];

pub const KGF_N: f64 = 9.80665;
const RAD: f64 = std::f64::consts::PI / 180.0;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum KneeDrive {
    Linkage,
    /// Rod → triangular bell crank pivoting on the thigh → rod → shin lever.
    Bellcrank,
    Belt,
    Direct,
}

/// Leg geometry, drive and structure inputs (mm, g, °).
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Design {
    pub knee_drive: KneeDrive,
    pub thigh_mm: f64,
    pub shin_mm: f64,
    pub crank_mm: f64,
    pub lever_mm: f64,
    pub coupler_mm: f64,
    pub crank_index_deg: f64,
    pub knee_servo_x_mm: f64,
    pub knee_servo_z_mm: f64,
    pub parallelogram: bool,
    /// Belt: true = cable drums, false = timing pulleys.
    pub belt_cable: bool,
    pub belt_pitch_mm: f64,
    pub servo_pulley_teeth: f64,
    pub knee_pulley_teeth: f64,
    pub servo_drum_radius_mm: f64,
    pub knee_drum_radius_mm: f64,
    pub link_section_w_mm: f64,
    pub link_section_h_mm: f64,
    pub pin_diameter_mm: f64,
    pub pin_contact_mm: f64,
    pub thigh_mass_g: f64,
    pub shin_mass_g: f64,
    pub foot_mass_g: f64,
    /// Swinging drive mass: pushrod, belt + knee pulley, or the knee servo (direct).
    pub drive_mass_g: f64,
    /// Knee drive efficiency η (incl. an inboard hub transfer).
    pub eta_knee: f64,
    /// Bell crank: pivot along / square to the thigh, arms, angle between the arms, rods.
    #[serde(default)]
    pub bell: Bell,
}

/// Bell crank geometry (mm, °); defaults match `DEFAULT_LEG` in model.ts.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Bell {
    pub pivot_mm: f64,
    pub pivot_offset_mm: f64,
    pub in_mm: f64,
    pub out_mm: f64,
    pub angle_deg: f64,
    pub rod1_mm: f64,
    pub rod2_mm: f64,
}

impl Default for Bell {
    fn default() -> Self {
        Bell {
            pivot_mm: 55.0,
            pivot_offset_mm: 0.0,
            in_mm: 25.0,
            out_mm: 25.0,
            angle_deg: 160.0,
            rod1_mm: 55.0,
            rod2_mm: 55.0,
        }
    }
}

impl Bell {
    /// Pivot on the thigh at θ2.
    fn pivot_at(&self, theta2: f64) -> Vec2 {
        add(
            scale(dir(theta2), self.pivot_mm),
            scale(dir(theta2 - 90.0), self.pivot_offset_mm),
        )
    }
}

/// The transmission angle further from 90°.
fn worst_mu(a: f64, b: f64) -> f64 {
    if sin_d(a) <= sin_d(b) {
        a
    } else {
        b
    }
}

pub fn sin_d(d: f64) -> f64 {
    (d * RAD).sin()
}
pub fn cos_d(d: f64) -> f64 {
    (d * RAD).cos()
}
/// Unit vector at a pitch angle (from −Z, positive backward).
pub fn dir(deg: f64) -> Vec2 {
    [-sin_d(deg), -cos_d(deg)]
}
fn add(a: Vec2, b: Vec2) -> Vec2 {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: Vec2, b: Vec2) -> Vec2 {
    [a[0] - b[0], a[1] - b[1]]
}
fn scale(a: Vec2, k: f64) -> Vec2 {
    [a[0] * k, a[1] * k]
}
fn len(a: Vec2) -> f64 {
    a[0].hypot(a[1])
}
fn unit(a: Vec2) -> Vec2 {
    let l = len(a);
    if l > 1e-12 {
        [a[0] / l, a[1] / l]
    } else {
        [0.0, 0.0]
    }
}
fn angle_of(v: Vec2) -> f64 {
    (-v[0]).atan2(-v[1]) / RAD
}
fn between(a: Vec2, b: Vec2) -> f64 {
    let c = (a[0] * b[0] + a[1] * b[1]) / (len(a) * len(b)).max(1e-12);
    c.clamp(-1.0, 1.0).acos() / RAD
}

impl Design {
    /// Geometry actually used (parallelogram lock, belt servo on the hip axis).
    pub fn effective(&self) -> Design {
        let mut d = self.clone();
        match d.knee_drive {
            KneeDrive::Belt => {
                d.knee_servo_x_mm = 0.0;
                d.knee_servo_z_mm = 0.0;
            }
            KneeDrive::Linkage if d.parallelogram => {
                d.coupler_mm = d.thigh_mm;
                d.lever_mm = d.crank_mm;
                d.knee_servo_x_mm = 0.0;
                d.knee_servo_z_mm = 0.0;
            }
            _ => {}
        }
        d
    }

    /// Belt / cable radii (servo on the hip axis, knee) in mm.
    pub fn drive_radii(&self) -> (f64, f64) {
        if self.belt_cable {
            (
                self.servo_drum_radius_mm.max(0.1),
                self.knee_drum_radius_mm.max(0.1),
            )
        } else {
            let r = |t: f64| t.max(1.0) * self.belt_pitch_mm / (2.0 * std::f64::consts::PI);
            (r(self.servo_pulley_teeth), r(self.knee_pulley_teeth))
        }
    }

    pub fn belt_ratio(&self) -> f64 {
        let (rs, rk) = self.drive_radii();
        rk / rs
    }
}

/// Leg pose for a thigh angle θ2 and shin world angle θ3.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pose {
    pub theta2: f64,
    pub theta3: f64,
    pub phi: f64,
    /// Knee servo angle; None when the linkage cannot assemble.
    pub alpha: Option<f64>,
    pub knee: Vec2,
    pub foot: Vec2,
    /// Transmission angle at the shin lever (linkage only).
    pub mu: Option<f64>,
}

/// Circle–circle intersection nearest to `guess`.
fn meet(c0: Vec2, r0: f64, c1: Vec2, r1: f64, guess: Vec2) -> Option<Vec2> {
    let dv = sub(c1, c0);
    let d = len(dv);
    if d < 1e-9 || d > r0 + r1 || d < (r0 - r1).abs() {
        return None;
    }
    let a = (r0 * r0 - r1 * r1 + d * d) / (2.0 * d);
    let h = (r0 * r0 - a * a).max(0.0).sqrt();
    let m = add(c0, scale(dv, a / d));
    let perp = [-dv[1] / d, dv[0] / d];
    let p1 = add(m, scale(perp, h));
    let p2 = sub(m, scale(perp, h));
    Some(if len(sub(p1, guess)) <= len(sub(p2, guess)) {
        p1
    } else {
        p2
    })
}

pub fn pose_from_angles(design: &Design, theta2: f64, theta3: f64) -> Pose {
    let d = design.effective();
    let knee = scale(dir(theta2), d.thigh_mm);
    let foot = add(knee, scale(dir(theta3), d.shin_mm));
    let phi = theta3 - theta2;
    match d.knee_drive {
        KneeDrive::Belt => Pose {
            theta2,
            theta3,
            phi,
            alpha: Some(theta2 + d.belt_ratio() * phi),
            knee,
            foot,
            mu: None,
        },
        KneeDrive::Direct => Pose {
            theta2,
            theta3,
            phi,
            alpha: Some(phi),
            knee,
            foot,
            mu: None,
        },
        KneeDrive::Bellcrank => {
            let lever_tip = add(
                knee,
                scale(dir(theta3 - 90.0 - d.crank_index_deg), d.lever_mm),
            );
            let fail = Pose {
                theta2,
                theta3,
                phi,
                alpha: None,
                knee,
                foot,
                mu: None,
            };
            let b = &d.bell;
            let bp = b.pivot_at(theta2);
            let pivot = [d.knee_servo_x_mm, d.knee_servo_z_mm];
            let guess = add(bp, scale(unit(sub(lever_tip, knee)), b.out_mm));
            let Some(out) = meet(bp, b.out_mm, lever_tip, b.rod2_mm, guess) else {
                return fail;
            };
            let in_tip = add(
                bp,
                scale(dir(angle_of(sub(out, bp)) + b.angle_deg), b.in_mm),
            );
            let guess = add(pivot, scale(unit(sub(in_tip, bp)), d.crank_mm));
            let Some(tip) = meet(pivot, d.crank_mm, in_tip, b.rod1_mm, guess) else {
                return fail;
            };
            let mu_shin = between(sub(lever_tip, out), sub(lever_tip, knee));
            let mu_in = between(sub(in_tip, tip), sub(in_tip, bp));
            Pose {
                alpha: Some(angle_of(sub(tip, pivot))),
                mu: Some(worst_mu(mu_shin, mu_in)),
                ..fail
            }
        }
        KneeDrive::Linkage => {
            let lever_tip = add(
                knee,
                scale(dir(theta3 - 90.0 - d.crank_index_deg), d.lever_mm),
            );
            let pivot = [d.knee_servo_x_mm, d.knee_servo_z_mm];
            let guess = add(pivot, scale(unit(sub(lever_tip, knee)), d.crank_mm));
            match meet(pivot, d.crank_mm, lever_tip, d.coupler_mm, guess) {
                None => Pose {
                    theta2,
                    theta3,
                    phi,
                    alpha: None,
                    knee,
                    foot,
                    mu: None,
                },
                Some(tip) => Pose {
                    theta2,
                    theta3,
                    phi,
                    alpha: Some(angle_of(sub(tip, pivot))),
                    knee,
                    foot,
                    mu: Some(between(sub(lever_tip, tip), sub(lever_tip, knee))),
                },
            }
        }
    }
}

/// Shin angle reached for servo angles θ2 and α (near `near`).
pub fn theta3_from_servos(design: &Design, theta2: f64, alpha: f64, near: f64) -> Option<f64> {
    let d = design.effective();
    match d.knee_drive {
        KneeDrive::Belt => Some(theta2 + (alpha - theta2) / d.belt_ratio()),
        KneeDrive::Direct => Some(theta2 + alpha),
        KneeDrive::Bellcrank => {
            let b = &d.bell;
            let pivot = [d.knee_servo_x_mm, d.knee_servo_z_mm];
            let tip = add(pivot, scale(dir(alpha), d.crank_mm));
            let knee = scale(dir(theta2), d.thigh_mm);
            let bp = b.pivot_at(theta2);
            // Branch guesses from the pose at `near`.
            let lever_ref = add(
                knee,
                scale(dir(near - 90.0 - d.crank_index_deg), d.lever_mm),
            );
            let out_ref = meet(
                bp,
                b.out_mm,
                lever_ref,
                b.rod2_mm,
                add(bp, scale(unit(sub(lever_ref, knee)), b.out_mm)),
            );
            let in_guess = match out_ref {
                Some(o) => add(bp, scale(dir(angle_of(sub(o, bp)) + b.angle_deg), b.in_mm)),
                None => add(bp, scale(dir(alpha), b.in_mm)),
            };
            let in_tip = meet(bp, b.in_mm, tip, b.rod1_mm, in_guess)?;
            let out = add(
                bp,
                scale(dir(angle_of(sub(in_tip, bp)) - b.angle_deg), b.out_mm),
            );
            let lever = meet(knee, d.lever_mm, out, b.rod2_mm, lever_ref)?;
            Some(angle_of(sub(lever, knee)) + 90.0 + d.crank_index_deg)
        }
        KneeDrive::Linkage => {
            let pivot = [d.knee_servo_x_mm, d.knee_servo_z_mm];
            let tip = add(pivot, scale(dir(alpha), d.crank_mm));
            let knee = scale(dir(theta2), d.thigh_mm);
            let guess = add(
                knee,
                scale(dir(near - 90.0 - d.crank_index_deg), d.lever_mm),
            );
            let lever = meet(knee, d.lever_mm, tip, d.coupler_mm, guess)?;
            Some(angle_of(sub(lever, knee)) + 90.0 + d.crank_index_deg)
        }
    }
}

/// Velocity ratios φ̇ = k_h·θ̇2 + k_a·α̇ (Q1 §5.5).
pub fn transmission(design: &Design, pose: &Pose) -> Option<(f64, f64)> {
    let alpha = pose.alpha?;
    let h = 0.02;
    let t = |t2: f64, a: f64| theta3_from_servos(design, t2, a, pose.theta3);
    let ap = t(pose.theta2, alpha + h)?;
    let am = t(pose.theta2, alpha - h)?;
    let hp = t(pose.theta2 + h, alpha)?;
    let hm = t(pose.theta2 - h, alpha)?;
    Some(((ap - am) / (2.0 * h), (hp - hm) / (2.0 * h) - 1.0))
}

/// Knee-back inverse kinematics; `clamped` is how far (mm) the target lies outside the reach.
pub fn inverse_kinematics(design: &Design, x: f64, z: f64, margin_mm: f64) -> (f64, f64, f64) {
    let (l1, l2) = (design.thigh_mm, design.shin_mm);
    let raw = x.hypot(z);
    let lo = (l1 - l2).abs() + margin_mm;
    let hi = l1 + l2 - margin_mm;
    let dist = raw.clamp(lo.min(hi), hi.max(lo));
    let c = (dist * dist - l1 * l1 - l2 * l2) / (2.0 * l1 * l2);
    let phi = c.clamp(-1.0, 1.0).acos() / RAD;
    let theta2 = (-x).atan2(-z) / RAD - (l2 * sin_d(phi)).atan2(l1 + l2 * cos_d(phi)) / RAD;
    (theta2, theta2 + phi, (dist - raw).abs())
}
