# Quadruped Leg Design Specification: Chassis-Mounted Parallelogram Linkage

This engineering document covers the complete kinematic geometry, range-of-motion (ROM) budget, servo rotation calculations, transmission angle optimization, and torque sizing for a **3-DOF quadruped leg** with chassis-mounted actuators (`40 × 20 × 40 mm` standard servo footprint).

---

## 1. System Architecture & Coordinate Convention

Each leg uses three degrees of freedom (DOF) arranged in the standard **Roll–Pitch–Pitch** configuration:

1. **Hip Abduction / Adduction ($\theta_1$):** Mounted along the longitudinal body axis ($X$-axis) to swing the leg laterally ($Y\text{–}Z$ plane).
2. **Hip Pitch ($\theta_2$):** Mounted transversely ($Y$-axis) on the shoulder bracket; drives the upper thigh link ($L_1$) directly.
3. **Knee Pitch via Chassis Servo ($\theta_3$):** Mounted transversely ($Y$-axis) on the shoulder bracket adjacent to the hip servo; drives the lower shin link ($L_2$) remotely through a **parallelogram four-bar linkage**.

### Angle Sign Convention (Sagittal $X\text{–}Z$ Plane)

All pitch angles are measured from the **vertical downward axis ($-Z$)** in the chassis reference frame:

* **$\theta_2$ (Thigh Angle):** $\theta_2 = 0^\circ$ when the thigh points straight down. $\theta_2 > 0^\circ$ swings the thigh **backward** ($-X$); $\theta_2 < 0^\circ$ swings the thigh **forward** ($+X$).
* **$\theta_3$ (Shin World Angle):** $\theta_3 = 0^\circ$ when the shin points straight down. Because the knee servo is mounted to the chassis, its shaft angle directly sets $\theta_3$.
* **$\phi_{\text{knee}}$ (Internal Knee Flexion Angle):** The relative bend angle between the thigh and the shin:

$$\phi_{\text{knee}} = \theta_3 - \theta_2$$


* $\phi_{\text{knee}} = 0^\circ$: Leg is completely straight ($180^\circ$ interior angle).
* $\phi_{\text{knee}} > 0^\circ$: Backward-pointing knee bend (standard canine/Spot configuration).



---

## 2. Reference Dimensions (Baseline Prototype)

The calculations in this document use the following baseline dimensions for a desktop-scale quadruped (~2.2 kg total mass):

| Parameter | Symbol | Baseline Value | Design Notes |
| --- | --- | --- | --- |
| **Thigh Length** | $L_1$ | $110\text{ mm}$ | Center-to-center distance from hip pivot to knee pivot |
| **Shin Length** | $L_2$ | $120\text{ mm}$ | Center-to-center distance from knee pivot to foot contact center |
| **Knee Servo Crank Radius** | $r_1$ | $25\text{ mm}$ | Distance from knee servo shaft to pushrod ball joint |
| **Shin Lever Tab Radius** | $r_2$ | $25\text{ mm}$ | Distance from knee pivot to pushrod ball joint ($r_2 = r_1$ for 1:1 ratio) |
| **Coupler Pushrod Length** | $L_c$ | $110\text{ mm}$ | Must satisfy $L_c = L_1$ for exact parallelogram motion |
| **Linkage Plane Offset** | $d_{\text{offset}}$ | $10\text{ mm}$ | Lateral $Y$-offset between thigh plane and pushrod plane to prevent collision |
| **Servo Max Travel** | $\Delta \alpha_{\max}$ | $180^\circ$ | Standard PWM servo (`DS3225`/`DS3235`); usable safe window $= 165^\circ$ |

---

## 3. Parallelogram Four-Bar Kinematics & Anti-Toggle Geometry

### 3.1 1:1 Angle Transfer

When opposite links are equal in length ($L_c = L_1$ and $r_2 = r_1$), the four-bar mechanism forms a true parallelogram. The shin lever remains parallel to the knee servo crank at all times:

$$\Delta \theta_3 = \Delta \alpha_{\text{knee}}$$

where $\alpha_{\text{knee}}$ is the rotation angle of the chassis-mounted knee servo.

### 3.2 Transmission Angle ($\mu$) & Toggle Prevention

The **transmission angle ($\mu$)** is the acute/obtuse angle between the coupler pushrod ($L_c$) and the driven shin lever ($r_2$). The axial force transferred through the pushrod to produce knee torque $\tau_{\text{knee}}$ is:

$$F_{\text{pushrod}} = \frac{\tau_{\text{knee}}}{r_2 \sin(\mu)}$$

* If $\mu \to 0^\circ$ or $\mu \to 180^\circ$, $\sin(\mu) \to 0$ and $F_{\text{pushrod}} \to \infty$, causing **mechanical lockup (toggle)**.
* **Design Rule:** Keep $\mu$ strictly inside the safe mechanical window of **$30^\circ \le \mu \le 150^\circ$** across the entire range of motion.

### 3.3 Optimal Crank Indexing Offset ($\gamma_0$)

Instead of mounting the crank perpendicular to the thigh when the leg is fully straight ($\phi_{\text{knee}} = 0^\circ$), index the servo horn and shin lever tab by an offset angle $\gamma_0 = 45^\circ$ so that $\mu = 90^\circ$ occurs at **mid-flexion** ($\phi_{\text{knee}} = 45^\circ$):

$$\mu(\phi_{\text{knee}}) = 90^\circ - (\phi_{\text{knee}} - \gamma_0) = 135^\circ - \phi_{\text{knee}}$$

Checking $\mu$ across a full $105^\circ$ knee bend range:

* **Full Extension ($\phi_{\text{knee}} = 0^\circ$):** $\mu = 135^\circ \le 150^\circ$ (Safe — 71% force efficiency, zero lockup)
* **Nominal Standing ($\phi_{\text{knee}} = 45^\circ$):** $\mu = 90^\circ$ (Optimal — 100% force efficiency)
* **Maximum Tuck ($\phi_{\text{knee}} = 105^\circ$):** $\mu = 30^\circ \ge 30^\circ$ (Safe — 50% force efficiency, zero lockup)

---

## 4. Servo Motor Max Rotation & Range of Motion (ROM) Calculations

Because the knee servo is fixed to the **chassis** rather than the thigh, rotating the hip while holding the knee servo stationary causes the knee joint to bend automatically. Therefore, the knee servo must absorb **both** the hip swing and the desired knee bend.

### 4.1 Governing Servo Angle Equations

1. **Hip Pitch Servo Angle ($\alpha_{\text{hip}}$):**

$$\alpha_{\text{hip}} = \alpha_{\text{hip,center}} + \theta_2$$


2. **Knee Pitch Servo Angle ($\alpha_{\text{knee}}$):**

$$\alpha_{\text{knee}} = \alpha_{\text{knee,0}} + \theta_3 = \alpha_{\text{knee,0}} + (\theta_2 + \phi_{\text{knee}})$$



### 4.2 Required Servo Rotation Span ($\Delta \alpha$)

To achieve a target hip swing range $[\theta_{2,\min}, \theta_{2,\max}]$ and internal knee bend range $[\phi_{\text{knee},\min}, \phi_{\text{knee},\max}]$:

* **Required Hip Servo Travel:**

$$\Delta \alpha_{\text{hip}} = \theta_{2,\max} - \theta_{2,\min}$$


* **Minimum & Maximum Shin World Angles ($\theta_3$):**

$$\theta_{3,\min} = \theta_{2,\min} + \phi_{\text{knee},\min}$$


$$\theta_{3,\max} = \theta_{2,\max} + \phi_{\text{knee},\max}$$


* **Required Knee Servo Travel:**

$$\Delta \alpha_{\text{knee}} = \theta_{3,\max} - \theta_{3,\min} = (\theta_{2,\max} - \theta_{2,\min}) + (\phi_{\text{knee},\max} - \phi_{\text{knee},\min})$$



### 4.3 Worked Numerical Check for a $180^\circ$ PWM Servo

Assume the following target workspace for walking, turning, and crouching:

* **Thigh Swing ($\theta_2$):** $-35^\circ$ (forward) to $+35^\circ$ (backward) $\implies \Delta \theta_2 = 70^\circ$
* **Internal Knee Bend ($\phi_{\text{knee}}$):** $15^\circ$ (extended) to $105^\circ$ (deep crouch/swing clearance) $\implies \Delta \phi_{\text{knee}} = 90^\circ$

**Step-by-step calculation:**

1. **Hip Servo Span:**

$$\Delta \alpha_{\text{hip}} = 35^\circ - (-35^\circ) = 70^\circ \quad (\text{uses } 39\% \text{ of a } 180^\circ \text{ servo})$$


2. **Knee Servo Extreme Positions:**

$$\theta_{3,\min} = -35^\circ + 15^\circ = -20^\circ \quad (\text{leg extended forward})$$


$$\theta_{3,\max} = +35^\circ + 105^\circ = +140^\circ \quad (\text{leg tucked backward})$$


3. **Total Knee Servo Span:**

$$\Delta \alpha_{\text{knee}} = 140^\circ - (-20^\circ) = 160^\circ$$


4. **Buffer Verification against $180^\circ$ Limit:**

$$\text{Remaining Margin} = 180^\circ - 160^\circ = 20^\circ \quad (10^\circ \text{ safety buffer at each end stop})$$



> **What if you need more than $165^\circ$ of knee travel?**
> If you want larger hip swings or deeper crouches on a $180^\circ$ PWM servo, increase the servo crank radius $r_1$ relative to the shin lever $r_2$ (e.g., $r_1 = 28\text{ mm}, r_2 = 22\text{ mm}$). This gives a mechanical step-up ratio of $\frac{r_1}{r_2} \approx 1.27\times$, turning $150^\circ$ of servo motion into $\sim 190^\circ$ of shin rotation (at the cost of $21\%$ lower knee torque).

---

## 5. Resulting Foot Workspace & Key Postures

Using the baseline lengths ($L_1 = 110\text{ mm}$, $L_2 = 120\text{ mm}$), the leg's vertical standing height $H$ and horizontal step reach $X$ are:

| Posture | $\theta_2$ (Hip) | $\phi_{\text{knee}}$ (Bend) | $\theta_3$ (Knee Servo) | Standing Height ($Z$) | Foot Offset ($X$) | Notes |
| --- | --- | --- | --- | --- | --- | --- |
| **Max Extension** | $0^\circ$ | $0^\circ$ | $0^\circ$ | $230.0\text{ mm}$ | $0.0\text{ mm}$ | Singular vertical limit; never command in gait |
| **Tall Stand (Low Heat)** | $-18^\circ$ | $34.5^\circ$ | $+16.5^\circ$ | $219.6\text{ mm}$ | $+0.2\text{ mm}$ | Foot directly under hip; minimal holding torque |
| **Nominal Walk Height** | $-27^\circ$ | $52.0^\circ$ | $+25.0^\circ$ | $206.8\text{ mm}$ | $-0.8\text{ mm}$ | Best balance of speed and ground clearance |
| **Forward Stride Touchdown** | $-35^\circ$ | $30.0^\circ$ | $-5.0^\circ$ | $209.7\text{ mm}$ | $+73.6\text{ mm}$ | Front foot placement ($+73.6\text{ mm}$ reach) |
| **Backward Push-Off** | $+15^\circ$ | $35.0^\circ$ | $+50.0^\circ$ | $183.4\text{ mm}$ | $-63.5\text{ mm}$ | Rear stance phase ($137.1\text{ mm}$ total stride) |
| **Rest / Crouch** | $-35^\circ$ | $105.0^\circ$ | $+70.0^\circ$ | $131.2\text{ mm}$ | $-49.7\text{ mm}$ | Lowers chassis onto belly pads before disabling PWM |

---

## 6. Forward & Inverse Kinematics (For ESP32 Firmware)

### 6.1 Sagittal Plane Forward Kinematics ($X, Z$)

Given hip angle $\theta_2$ and chassis knee angle $\theta_3$, the foot position $(X, Z)$ relative to the hip pivot is:

$$X = -L_1 \sin(\theta_2) - L_2 \sin(\theta_3)$$

$$Z = -L_1 \cos(\theta_2) - L_2 \cos(\theta_3)$$

### 6.2 Sagittal Plane Inverse Kinematics ($\theta_2, \theta_3$)

Given a target foot coordinate $(X, Z)$ where $Z < 0$:

1. **Radial distance from hip to foot ($D$):**

$$D = \sqrt{X^2 + Z^2}, \quad \text{clamped to } [\vert{}L_1 - L_2\vert{} + 5,\; L_1 + L_2 - 5]$$


2. **Internal Knee Bend Angle ($\phi_{\text{knee}}$) via Law of Cosines:**

$$\cos(\phi_{\text{knee}}) = \frac{D^2 - L_1^2 - L_2^2}{2 L_1 L_2}$$


$$\phi_{\text{knee}} = \arccos\left(\operatorname{clamp}\left(\frac{D^2 - L_1^2 - L_2^2}{2 L_1 L_2},\; -1,\; 1\right)\right)$$


3. **Thigh Angle ($\theta_2$):**

$$\theta_2 = \operatorname{atan2}(-X, -Z) - \operatorname{atan2}\left(L_2 \sin(\phi_{\text{knee}}),\; L_1 + L_2 \cos(\phi_{\text{knee}})\right)$$


4. **Chassis Knee Servo Command ($\theta_3$):**

$$\theta_3 = \theta_2 + \phi_{\text{knee}}$$



---

## 7. Static Torque & Servo Sizing Verification

Assume total robot mass $m = 2.2\text{ kg}$ ($W = 21.58\text{ N}$). During a **trot gait**, only **2 diagonal legs** support the entire body weight at any instant, so each stance leg carries:

$$F_{\text{leg}} = \frac{W}{2} = 10.79\text{ N} \quad (\approx 1.10\text{ kgf per stance leg})$$

### 7.1 Peak Knee Torque ($\tau_{\text{knee}}$)

At the nominal walking height ($\theta_3 = 25^\circ$), the horizontal moment arm from the knee pivot to the vertical ground reaction force is:

$$d_{\text{knee}} = L_2 \sin(\theta_3) = 12.0\text{ cm} \times \sin(25^\circ) = 5.07\text{ cm}$$

Including the transmission angle factor at $\phi_{\text{knee}} = 52^\circ$ ($\mu = 135^\circ - 52^\circ = 83^\circ$, $\sin(83^\circ) = 0.993$):

$$\tau_{\text{knee,static}} = \frac{F_{\text{leg}} \cdot d_{\text{knee}}}{\sin(\mu)} = \frac{1.10\text{ kgf} \times 5.07\text{ cm}}{0.993} = 5.62\text{ kg}\cdot\text{cm}$$

Applying a **$2.5\times$ dynamic safety factor** for footstep impact and acceleration:

$$\tau_{\text{knee,required}} = 5.62 \times 2.5 = 14.05\text{ kg}\cdot\text{cm}$$

### 7.2 Peak Hip Pitch Torque ($\tau_{\text{hip}}$)

At maximum backward push-off ($X = -6.35\text{ cm}$ behind the hip pivot):

$$\tau_{\text{hip,static}} = F_{\text{leg}} \cdot \vert{}X\vert{} = 1.10\text{ kgf} \times 6.35\text{ cm} = 6.99\text{ kg}\cdot\text{cm}$$

$$\tau_{\text{hip,required}} = 6.99 \times 2.5 = 17.48\text{ kg}\cdot\text{cm}$$

### 7.3 Actuator Selection Verdict

* **Minimum Required Torque:** **$17.5\text{ kg}\cdot\text{cm}$** continuous/dynamic headroom.
* **V1 Prototype (`25 kg·cm` or `35 kg·cm` PWM servo, e.g., `DS3225` / `DS3235`):** Operates at **22%–28% of stall torque** during normal standing/walking—well below the 50% thermal danger threshold.
* **V2 Upgrade (`30 kg·cm` 12V `STS3215` serial bus servo):** Drop-in physical replacement with **18%–23% static load ratio** and full temperature/current telemetry.

---

## 8. PWM Calibration & Firmware Safety Limits (ESP32 + PCA9685)

When mapping $\theta_2$ and $\theta_3$ to a standard $50\text{ Hz}$ ($20,000\,\mu\text{s}$ period) PWM servo ($500\,\mu\text{s} = 0^\circ$, $1500\,\mu\text{s} = 90^\circ$, $2500\,\mu\text{s} = 180^\circ$):

1. **Mounting Calibration Offset ($\alpha_{\text{zero}}$):**
* Assemble each servo horn at its **mechanical center ($1500\,\mu\text{s} = 90^\circ$)** when the joint is in its nominal mid-range pose:
* Hip servo at $1500\,\mu\text{s} \implies \theta_2 = 0^\circ$ (thigh vertical).
* Knee servo at $1500\,\mu\text{s} \implies \theta_3 = +60^\circ$ (midpoint of $[-20^\circ, +140^\circ]$).




2. **Angle-to-Microsecond Conversion:**

$$\text{Pulse}_{\text{hip}}(\mu\text{s}) = 1500 + \left(\theta_2 \times \frac{2000}{180}\right)$$


$$\text{Pulse}_{\text{knee}}(\mu\text{s}) = 1500 + \left((\theta_3 - 60^\circ) \times \frac{2000}{180}\right)$$


3. **Mandatory Software Clamps (Preventing Linkage Collision):**
Before writing to the `PCA9685`, always enforce two independent clamps in code:
* **Joint Space Clamp:** $-35^\circ \le \theta_2 \le +35^\circ$ and $-20^\circ \le \theta_3 \le +140^\circ$.
* **Coupled Knee Bend Clamp:** Enforce $10^\circ \le (\theta_3 - \theta_2) \le 105^\circ$ so the pushrod never enters a toggle position even if an inverse kinematics target is out of bounds.