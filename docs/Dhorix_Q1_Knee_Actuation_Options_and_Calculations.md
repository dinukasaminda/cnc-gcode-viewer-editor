# Dhorix Q1 — Knee Actuation Mechanisms and Parametric Calculations

**Document type:** Mechanical design reference / simulation specification  
**Robot:** Original 8-DOF dog-style quadruped (2 actuators per leg)  
**Scope:** Compare a knee-mounted servo with remote knee actuation using rods and linkages.  
**Dimensions:** **Variables only.** Choose all dimensions, servo limits, masses, and materials during CAD design and validation. This document intentionally specifies no fixed measurements.

---

## 1. What are these mechanisms called?

| Option | Recommended technical name | How the knee is driven | Principal distinction |
|---|---|---|---|
| **A** | **Direct-drive knee joint** / **knee-mounted servo** | Servo output at the knee rotates the shin directly | Simple serial 2R leg; knee actuator moves with the thigh |
| **B** | **Remote knee actuation with pushrod linkage** / **chassis-mounted knee servo** | Knee servo is on the chassis; its crank drives a connecting rod to a rocker attached to the shin | If the two chassis pivot points are separate, the overall planar arrangement is generally a **five-bar closed-loop mechanism**, not a simple four-bar |
| **C** | **Four-bar (parallelogram) knee linkage** / **coaxial hip–knee remote actuation** | Actuator crank and hip pivot share the same axis (or are made equivalent by a suitable coaxial drive); rod transmits motion to the shin | Thigh serves as the reference link of a **four-bar**; parallelogram geometry provides a simple angular relationship |
| **D** | **Belt-driven / cable-driven remote knee actuation** | Knee servo near the chassis transmits through a belt, pulley, or cable | Moving mass can be reduced, but adds tensioning, routing and elastic compliance |

**Practical terminology:** What makers often call a **“four-bar knee”** may be a longer multi-link leg assembly if the actuator pivot is offset from the hip. Use the actual pivot graph in CAD to determine whether it is a four-bar or five-bar mechanism. Likewise, the term *remote-actuated knee* applies to both B and C.

**Recommended first comparison:** **A vs. B/C**. Simulate them all with the same desired foot motion and actuator limits; choose by torque margin, range, inertia, collision clearance, printable strength and serviceability.

---

## 2. Shared coordinate system and symbols

For each leg, analyze motion in the robot's **X–Z plane**:

- **X**: forward (horizontal); **Z**: up (vertical); joint rotation axes are along **Y**.
- **H**: hip pivot; use `H = (0, 0)` in leg-local coordinates.
- **K**: knee pivot.
- **F**: foot contact/reference point.
- `q_h`: thigh angle from +X (positive counterclockwise when viewed along the chosen Y convention).
- `q_k`: shin angle relative to thigh; `q_k = 0` when thigh and shin point in the same direction.
- `L_1`: hip-to-knee length; `L_2`: knee-to-foot length.
- `m_i`: component mass; `I_i`: mass moment of inertia about the relevant axis.
- `g`: gravitational acceleration; `F = (F_x, F_z)`: external force at the foot.
- `τ_h`, `τ_k`: required *physical joint* torques; `τ_{m,h}`, `τ_{m,k}`: actuator torques.
- `η`: mechanism efficiency (`0 < η ≤ 1`), measured or conservatively estimated.
- `SF`: chosen torque safety factor; `τ_cont`: justified continuous servo torque limit; `τ_peak`: short-duration permitted torque limit.
- All angles in equations are **radians**. Keep linear dimensions in **one consistent unit system** when calculating force and torque (SI metres, newtons, N·m recommended).

> **Important:** Advertised hobby-servo “kg·cm” values normally describe a **stall torque rating**, not guaranteed continuous torque. Convert only when needed: `τ[N·m] = τ[kgf·cm] × g / 100`, with `g` in m/s². Establish continuous limits through supplier data and thermal measurements.

---

## 3. Shared 2-link leg kinematics (all options)

The *foot path* depends on the two effective joint angles, regardless of whether the knee is direct-driven or linked.

### 3.1 Forward kinematics

Let `u(θ) = (cos θ, sin θ)` and `u_perp(θ) = (−sin θ, cos θ)`.

```text
K = H + L_1 u(q_h)
F = K + L_2 u(q_h + q_k)

x_F = L_1 cos(q_h) + L_2 cos(q_h + q_k)
z_F = L_1 sin(q_h) + L_2 sin(q_h + q_k)
```

### 3.2 Inverse kinematics (foot position → joint angles)

```text
D = (x_F² + z_F² − L_1² − L_2²) / (2 L_1 L_2)

q_k = ± acos(D)
q_h = atan2(z_F, x_F) − atan2(L_2 sin(q_k), L_1 + L_2 cos(q_k))
```

- Require `−1 ≤ D ≤ 1`; otherwise the target is unreachable.
- The `±` sign corresponds to two configurations (e.g. knee bent forward/backward). Choose one consistent branch based on the original leg design and joint stops.
- Reachability bounds: `|L_1 − L_2| ≤ sqrt(x_F² + z_F²) ≤ L_1 + L_2`, further restricted by mechanical angle limits and collisions.

### 3.3 Foot Jacobian

```text
          [ −L_1 sin(q_h) − L_2 sin(q_h + q_k),  −L_2 sin(q_h + q_k) ]
J(q)   =  [  L_1 cos(q_h) + L_2 cos(q_h + q_k),   L_2 cos(q_h + q_k) ]

v_foot = J(q) [ q_h_dot, q_k_dot ]ᵀ
τ_foot = J(q)ᵀ [ F_x, F_z ]ᵀ
```

`τ_foot` is the joint torque associated with the specified force using a single consistent force/sign convention. Add gravity and dynamic demands as needed; do **not** double count foot reactions and body-support loads. Avoid near-singular, near-straight or fully folded configurations where controllability or force direction deteriorates.

---

## 4. Option A — Direct servo mounted at the knee

### 4.1 Mechanical topology

```text
CHASSIS ── [Hip servo, Y axis] ── THIGH ── [Knee servo, Y axis] ── SHIN ── FOOT
```

- The hip servo rotates the thigh.
- The knee servo is carried by the thigh; its output drives the shin.
- Support the opposite side of the knee with a **bearing or bushing**. The servo spline should **not** carry all side and bending loads.

### 4.2 Servo command relationship

```text
α_h = q_h + offset_h
α_k = q_k + offset_k
```

`offset_h` and `offset_k` are calibration offsets determined by how the servo horns are mounted. Reverse signs as required for mirrored legs.

### 4.3 Static/dynamic sizing

For an ideal direct joint with no added reduction:

```text
|τ_{m,k}| ≥ SF × |τ_k|required / η_direct
|τ_{m,h}| ≥ SF × |τ_h|required / η_hip
```

For a quasi-static gravitational hip-load estimate, using each component center of mass `C_i`:

```text
|τ_{h,gravity}| = | Σ_i (−m_i g (x_{C_i} − x_H)) |
```

For a gravity-only knee-load estimate, sum only masses **downstream of the knee**:

```text
|τ_{k,gravity}| = | Σ_{i downstream} (−m_i g (x_{C_i} − x_K)) |
```

The mass of the knee-mounted servo contributes to **hip** load and moving inertia, even though it may be located at the knee pivot. For dynamic walking, compute torque using a multibody model rather than only these static sums.

### 4.4 Advantages and limitations

**Advantages:** simplest CAD, few linkage pins, straightforward MuJoCo model, easy angle calibration, high direct positional predictability.  
**Limitations:** more moving leg mass, greater hip inertia, larger knee housing, potentially higher impact loading on the servo.

---

## 5. Option B — Chassis-mounted knee servo with an offset pushrod (five-bar assembly)

### 5.1 Geometry and correct mechanism name

```text
 H = hip pivot on chassis
 S = independent knee-servo pivot on chassis
 K = knee pivot on the rotating thigh
 A = end of knee-servo crank
 B = end of rocker rigidly attached to shin

 Chassis: H ↔ S
 Thigh:   H ↔ K
 Crank:   S ↔ A
 Rod:     A ↔ B
 Shin:    K ↔ B and K ↔ F
```

When `S ≠ H`, there are **five rigid links including the chassis** and **five revolute connections** (hip, servo crank, knee, crank–rod, rod–rocker). The planar mobility is `M = 3(N − 1) − 2J = 2`, with the two independent actuators at H and S (assuming ordinary nondegenerate joints).

**Variables:**

| Symbol | Meaning |
|---|---|
| `S = (s_x, s_z)` | Chassis knee-servo pivot position relative to H |
| `a` | Knee-servo crank radius, S→A |
| `b` | Connecting rod length, A→B |
| `r` | Knee rocker radius, K→B |
| `δ` | Fixed angular offset from shin direction to rocker direction |
| `α` | Knee-servo crank angle in chassis coordinates |
| `q_h`, `q_k` | Physical hip and knee angles |

### 5.2 Position equations / loop closure

```text
H = (0, 0)
S = (s_x, s_z)
K = H + L_1 u(q_h)
A = S + a u(α)
B = K + r u(q_h + q_k + δ)

f(q_h, q_k, α) = |B − A|² − b² = 0
```

This is the primary equation Codex or a parametric CAD/simulation script should enforce. It accounts for the fact that **moving the hip changes the linkage geometry even when the knee actuator does not move**.

### 5.3 Forward transmission: actuator angle → knee angle

For specified `q_h` and `α`:

```text
C = A − K
c = |C|
γ = atan2(C_z, C_x)
Q = (r² + c² − b²) / (2 r c)

θ = γ ± acos(Q)
q_k = θ − q_h − δ
```

The solution exists only if `c > 0` and `−1 ≤ Q ≤ 1`, equivalently `|r − b| ≤ c ≤ r + b`. Track the correct open/crossed assembly branch continuously; do not jump between branches.

### 5.4 Inverse transmission: desired knee angle → knee servo command

For specified `q_h` and desired `q_k`:

```text
B = K + r u(q_h + q_k + δ)
E = B − S
e = |E|
γ_s = atan2(E_z, E_x)
Q_s = (a² + e² − b²) / (2 a e)

α = γ_s ± acos(Q_s)
```

Check `e > 0`, `−1 ≤ Q_s ≤ 1`, servo range, geometry branch and collisions. This formula is useful for converting a MuJoCo knee-angle trajectory to servo PWM commands.

### 5.5 Velocity and torque transmission (including hip coupling)

Let:

```text
D = B − A
β = q_h + q_k + δ
P_h = L_1 u_perp(q_h) + r u_perp(β)
P_k = r u_perp(β)
P_a = a u_perp(α)
```

Differentiate `|B − A|² = b²`:

```text
(D · P_h) q_h_dot + (D · P_k) q_k_dot − (D · P_a) α_dot = 0

k_h = −(D · P_h) / (D · P_k)
k_a =  (D · P_a) / (D · P_k)

q_k_dot = k_h q_h_dot + k_a α_dot
```

At fixed hip angle, the ideal magnitude relationship is:

```text
|τ_k,available| ≈ η_link × |τ_{m,k}| / |k_a|
|τ_{m,k,required}| ≈ |τ_k,required| × |k_a| / η_link
```

Because knee motion also depends on hip motion, **the hip actuator experiences coupled linkage loading**. In the ideal lossless static transformation, for physical joint torques `τ_h` and `τ_k`:

```text
τ_{m,h} = τ_h + k_h τ_k
τ_{m,k} = k_a τ_k
```

Apply realistic efficiency and friction separately for design sizing. The relations are local to a pose. If `D · P_k` approaches zero, the linkage reaches a **kinematic singularity / toggle**: the angle mapping and forces become highly sensitive. Do not select a working range that approaches such positions.

### 5.6 Advantages and limitations

**Advantages:** lower moving leg mass; actuator easier to protect and service; narrower knee; potential mechanical leverage optimization.  
**Limitations:** extra pivots, rod and fasteners; backlash; more complex geometry and torque coupling; higher collision risk; must solve constraints and maintain assembly branch.

---

## 6. Option C — Coaxial four-bar / parallelogram remote knee drive

This is a special, easier-to-control remote-drive configuration. The knee-drive crank rotates about the **same geometric center as the hip pivot** (`S = H`), while the thigh rotates independently about that center. The actuator packaging may require concentric/coaxial shafts or an equivalent mechanical arrangement; two ordinary servos cannot simply occupy the same physical space.

The linkage, viewed *relative to the thigh*, contains:

1. Thigh segment `H→K` (reference link of length `L_1`).
2. Input crank `H→A` (length `a`).
3. Connecting rod `A→B` (length `b`).
4. Knee rocker `K→B` (length `r`, rigidly connected to the shin).

### 6.1 General four-bar geometry

```text
S = H
K = H + L_1 u(q_h)
A = H + a u(α)
B = K + r u(q_h + q_k + δ)
|B − A|² = b²
```

Compute actuator-to-knee mapping with the same formulas as Option B, setting `S = H`. This is a **four-bar loop relative to the moving thigh**, rather than a conventional fixed-ground crank-rocker viewed in global coordinates.

### 6.2 Special case: true parallelogram

If `a = r` and `b = L_1`, and the mechanism stays on the **non-crossed parallelogram branch**:

```text
B = K + a u(α)
β = α
q_k = α − q_h − δ

α = q_h + q_k + δ
q_k_dot = α_dot − q_h_dot
```

For this ideal case, the relative knee mapping is simple and has unity angular transmission magnitude. The knee actuator still must compensate for hip angle changes to keep a particular physical knee angle. Ideal static coupling:

```text
τ_{m,h} = τ_h − τ_k
τ_{m,k} = τ_k
```

Signs depend on axis and servo mounting conventions. Validate positive directions in simulation; do not use these signed equations blindly for mirrored legs.

### 6.3 Advantages and limitations

**Advantages:** reduced moving mass, transparent angle relationship in a true parallelogram, convenient control after calibration.  
**Limitations:** coaxial packaging is harder; four-bar pins and rod need excellent stiffness; mechanical interference and non-crossed branch must be checked.

---

## 7. Option D — Belt or cable remote knee drive (alternative)

If belt pulleys are used, define `R_in`, `R_out` as pitch radii, and `α_in`, `q_out` as angular positions relative to the appropriate moving reference frame.

For an ideal no-slip belt stage:

```text
q_out_dot = σ (R_in / R_out) α_in_dot
|τ_out| ≈ η_belt × |τ_in| (R_out / R_in)
```

`σ` is the routing-dependent sign. **If a pulley is mounted on a rotating thigh, include the hip's angular motion** in the belt reference-frame model; the simple equations above alone are insufficient for a full leg. Belt/cable stretch, pretension, pulley bearings and maintenance strongly affect positioning accuracy.

---

## 8. Common calculations for comparing options

| Calculation | Formula / process | Why it matters |
|---|---|---|
| Foot position | `F = H + L_1 u(q_h) + L_2 u(q_h + q_k)` | Common output across mechanisms |
| Reachability | `|L_1 − L_2| ≤ |F−H| ≤ L_1 + L_2` plus joint bounds | Confirm crouch, step and reach |
| Foot speed | `v_F = J(q) q_dot` | Determine gait speed and servo-speed demand |
| Stance joint load | `τ_foot = J(q)ᵀ F` | Estimate force from ground contact |
| Gravity moment | `τ_g = Σ r_{C_i} × (m_i g_vec)` about each pivot | Determine static hold torque |
| Dynamic joint load | `M(q) q_ddot + C(q,q_dot) + G(q) = τ_joint + Jᵀ F_contact` | Estimate peak walking demands; use consistent sign conventions |
| Direct servo demand | `|τ_servo| ≥ SF |τ_joint| / η` | Validate direct-drive margin |
| Remote servo demand | `|τ_{m,k}| ≈ |τ_k k_a| / η` | Include pose-dependent linkage ratio |
| Hip–knee coupling | `τ_{m,h} ≈ τ_h + k_h τ_k` (ideal) | Size the hip servo correctly |
| Servo speed | Direct: `α_k_dot = q_k_dot`; remote: solve `q_k_dot = k_h q_h_dot + k_a α_dot` | Check whether gait is achievable |
| Mechanical power | `P_mech = |τ ω|` per actuator | Evaluate energy demand (does not replace electrical analysis) |
| Ideal load estimate | `F_tip = |τ_joint| / |moment_arm|` | Understand joint force at a given pose |
| Acceleration from torque | Calculate with full mass/inertia model; simplified about one isolated axis: `α_ddot ≈ τ_net / I_eq` | Compare transient response |
| Battery energy | `E_nom = V_nom × Q_Ah` | Approximate nominal energy budget |
| Runtime estimate | `t ≈ E_usable / P_avg_electrical` | Estimate operating time, including electronics |
| Temperature / duty | `τ_cont` and allowed duty cycle from testing/specification | Prevent overheating |
| Link stress | `σ_bend = M_bend c / I_section` | Evaluate printed link bending |
| Pin bearing pressure | `p ≈ F_pin / (d_pin × t_contact)` | Avoid crushing/ovaling printed pivot holes |
| Deflection | `δ` from beam model or FEA using actual section, supports and material | Limit flex and backlash |
| Structural safety | `SF_struct = allowable_stress / predicted_stress` | Set print and design margin |

**Note on joint torque signs:** Choose a single convention for forces applied *to the robot* versus forces *by the robot*, and for torque about the Y axis. A simulation solver may present ground reaction forces with a different sign; use magnitudes for preliminary sizing and a consistent convention for control.

---

## 9. Design variables to create in Fusion 360

### Leg, body and actuator

```text
L_1, L_2                 # hip-to-knee and knee-to-foot distances
q_h_min, q_h_max         # usable hip-angle limits
q_k_min, q_k_max         # usable physical knee-angle limits
servo_case_X/Y/Z        # measured chosen servo body envelope
servo_mount_spacing     # mounting pattern of the chosen servo
servo_horn_radius       # usable horn and attachment geometry
shaft_diameter          # independent supported axle diameter
bearing_bore/OD/width   # actual bearing geometry
wall_thickness          # printed wall specification
assembly_clearance      # printer-fit and motion clearance
link_section_dims       # printed thigh/shin profiles
foot_geometry           # foot contact and compliance geometry
```

### Remote linkage (Options B/C)

```text
s_x, s_z                 # knee servo pivot relative to hip (B only)
a                        # input crank length
b                        # connecting rod hole-center distance
r                        # knee rocker length
delta                    # rocker-to-shin angular offset
alpha_min, alpha_max     # knee servo allowed output rotation
pivot_pin_diameter       # pin size
rod_offset               # lateral spacing from thigh to connecting rod
linkage_clearance        # clearance around rods/heads and body
```

### Mass, torque and performance

```text
m_chassis, m_servo, m_thigh, m_shin, m_foot
center_of_mass_each, inertia_each
F_foot_required, step_height, stride_length, gait_frequency
servo_tau_cont, servo_tau_peak, servo_omega_max
eta_direct, eta_linkage, SF_torque, SF_structure
mu_foot, battery_voltage, battery_capacity, P_average
```

Treat *all* these as configurable parameters. Do not substitute placeholder component dimensions into final CAD without measuring the purchased parts.

---

## 10. Fusion 360 modeling workflow

1. **Original geometry:** Create `Chassis`, `HipJoint`, `Thigh`, `KneeJoint`, `Shin`, `Foot`, `ServoBracket` as separate components.
2. **Test Option A:** Place one servo at hip and one at knee. Add revolute joints along the Y axis; drive each joint and check collisions.
3. **Test Option B:** Move the knee servo to chassis; add `ServoCrank`, `ConnectingRod`, `KneeRocker` and true pin revolute joints. Close the loop geometrically and test both motor inputs. Use an assembly/simulation method that supports kinematic loops; do not leave the rod merely visually attached.
4. **Test Option C:** Align the knee crank with the hip axis; use a coaxial configuration or make an equivalent ideal kinematic prototype. Confirm non-crossed parallelogram motion and packaging feasibility.
5. **Use parameters:** Keep all link lengths, servo positions, travel stops, pivot offsets and clearances editable.
6. **Run motion studies:** Sweep hip and knee angles across the required reachable region. Record collisions, interferences, toggle configurations, link bending and servo-horn loading.
7. **Compare mass:** Determine total leg mass, mass carried by the thigh, and joint-axis inertias from material-assigned components.
8. **Export for dynamics:** Create an equivalent URDF/MJCF; closed linkage models may require equality constraints or a reduced-coordinate equivalent with actuator-transmission equations.

**Export caveat:** A simple URDF tree does not directly represent every closed-loop linkage. Do not assume that exporting connected solids automatically preserves the remote linkage's constraints or gearing. Validate forward motion and actuator mapping inside MuJoCo.

---

## 11. Simulation test matrix — MuJoCo

| Test | Option A | Option B | Option C | Required recorded output |
|---|---|---|---|---|
| Joint range / limits | ✓ | ✓ | ✓ | Physical `q_h`, `q_k` vs servo commands |
| Self-collision | ✓ | ✓ | ✓ | Clearance / collision contact pairs |
| Static standing | ✓ | ✓ | ✓ | Servo holding torque; contact force |
| Crouch / rise | ✓ | ✓ | ✓ | Required torque, angle, time |
| Swing leg | ✓ | ✓ | ✓ | Foot trajectory tracking error |
| Walk / turn | ✓ | ✓ | ✓ | Stability, slip, velocity, energy |
| Uneven surfaces | ✓ | ✓ | ✓ | Foot slip, stall, tipping events |
| Near-singularity sweep | N/A for four-bar loop | **Critical** | **Critical** | `k_a`, `k_h`, transmission angle and torque |
| Servo saturation | ✓ | ✓ | ✓ | Position tracking when torque/speed limits reached |
| Joint backlash sensitivity | ✓ | ✓ | ✓ | Foot-position error under clearance |
| Failure / obstruction | ✓ | ✓ | ✓ | Peak torque, emergency-stop response |
| Mass sensitivity | ✓ | ✓ | ✓ | Performance as robot payload increases |

### Model fidelity

- Use measured servo **speed, continuous-safe torque, stall behavior and motor current** when available. Do not assume rated stall torque is available continuously.
- Simulate actuator angle limits, velocity saturation, torque saturation, backlash/compliance and gearbox backlash as appropriate.
- Use actual printed-part mass and estimated inertias; include chassis, camera, battery and anticipated payload.
- Run each test with the **same target foot trajectory**, support load and environmental conditions for a fair A/B/C comparison.
- Add realistic ground contact and friction; contact dynamics and stepping performance cannot be inferred from a CAD motion study alone.

---

## 12. Decision criteria

Use your simulation results to fill this table; don't treat the qualitative expectations below as guaranteed outcomes.

| Criterion | A — Knee servo on joint | B — Offset remote pushrod | C — Coaxial four-bar |
|---|---|---|---|
| Number of leg actuators | Same (2) | Same (2) | Same (2) |
| Moving distal mass | Higher | Lower | Lower |
| CAD simplicity | **Easiest** | More complex | Medium geometry; harder coaxial packaging |
| Control math | Simple | **Coupled / nonlinear** | Simplest for ideal parallelogram |
| Linkage backlash | Fewer extra joints | More pivot clearances | More pivot clearances |
| Servo accessibility | Knee is exposed | Both near chassis | Both near hip |
| Potential for printed parts | Good | Good | Good with suitable shaft/coupling design |
| Best reason to choose | Rapid V1 validation | Reduced leg inertia with flexible layout | Reduced inertia with clear angular mapping |

**Recommended prototyping order:**

1. **Model Option A first** to establish working joint angles, loads and foot trajectory.
2. **Model Option B** if the goal is to keep the knee servo entirely on the chassis with independently located pivot points.
3. **Model Option C** if you can accommodate coaxial actuation and want a simple, predictable parallelogram relationship.
4. Choose the option only after measuring actuator/thermal margins, linkage singularities, mass/inertia, clearance and robustness.

---

## 13. Commercial design and safety notes

- Design original CAD parts and document the design process; do not reuse other projects' geometry or marketing without checking rights.
- Linkage mechanisms are general engineering ideas, but **commercial freedom to operate** depends on specific patents, registered designs and territories. Review prior art and legal requirements before selling.
- Use real bolts, bearings or bushings at heavily loaded pivots; prevent servo horns from serving as unsupported structural shafts.
- Include physical joint stops and software angle limits; avoid configurations where the linkage can jam or cross its assembly branch.
- Protect moving linkages with guards where possible, and test pinch points, power loss, stalled servos, and feet stuck against obstacles.

---

## 14. Technical references

The following explain mechanism terminology and relevant design approaches; they are **engineering references**, not CAD parts to copy.

1. *Design and Control of an Open-Source, Low Cost, 3D Printed Dynamic Quadruped Robot* — describes remotely driven knees and 3D-printable parallelogram linkage: https://www.mdpi.com/2076-3417/11/9/3762
2. *Machine and Mechanism Theory — Example: Four-bar kinematic analysis* — loop-closure equations and actuator/output relationships: https://ingmec.ual.es/tmm/L02_05_example1.html
3. *Mechanism, Actuation, Perception, and Control of Highly Dynamic Multilegged Robots: A Review* — overview of transmission systems in legged robots: https://link.springer.com/article/10.1186/s10033-020-00485-9
4. *Single-Leg Structural Design and Foot Trajectory Planning for a Novel Bioinspired Quadruped Robot* — serial and linkage leg configurations: https://onlinelibrary.wiley.com/doi/full/10.1155/2021/6627043

---

**Deliverable expectation:** The chosen design must expose `q_h` and `q_k` (physical hip/knee angles), actuator commands, real joint limits, output foot position, torque requirements and stress/clearance results. Do not select a linkage solely because it looks mechanically compact.
