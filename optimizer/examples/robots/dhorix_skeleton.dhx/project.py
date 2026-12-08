"""Dhorix Skeleton: a bare robot frame, all servos, struts and plates.

A biped servo skeleton: an aluminium-style frame of plates, standoffs and open
strut links, with the servo at every joint on show, a sensor head and gripper
hands. Run by Dhorix (Robot lab, MCP robot tools). Millimetres, degrees,
kilograms; X forward, Y to the robot's left, Z up. Each component's frame sits
on the pivot of the joint that moves it; the pelvis frame sits between the
hips. Masses are entered estimates including the servos.

Every joint seats flush, which the joint check verifies: hinges (elbows, knees,
ankles) on a flat strut end through the pivot, turning joints (waist, neck,
shoulders, hips) on servo horn hubs centred on their axis.
"""

import dhorix as dx
from parts.frame import block, foot_plate, gripper, hub, plate, servo, standoffs, strut
from parts.head import sensor_head

robot = dx.Robot("Dhorix Skeleton", root="pelvis",
                 description="Servo-frame biped: waist, neck, shoulders, elbows, hips, knees, ankles")

alu = robot.material("aluminium", color_rgb=(196, 200, 206), finish="satin",
                     description="Frame plates, struts, brackets and standoffs")
servo_black = robot.material("servo_black", color_rgb=(32, 34, 38), finish="matte",
                             description="Servo bodies")
horn = robot.material("horn_orange", color_rgb=(240, 140, 40), finish="gloss",
                      description="Servo horns and hubs")
pcb = robot.material("pcb_green", color_rgb=(30, 120, 64), finish="satin",
                     description="Controller board")
rubber = robot.material("rubber", color_rgb=(46, 48, 54), finish="matte",
                        description="Battery pack and soles")


def side_hub(component, sign, diameter_mm=14):
    """A horn hub along +Y (left, sign 1) or -Y (right) from the pivot."""
    component.part("horn", horn, hub(diameter_mm, 4, axis="Y"),
                   rotation_deg=(0, 0, 0 if sign > 0 else 180))


# --- Pelvis (root): hip servos on their axle, a frame plate, the waist servo.
hips = robot.component("pelvis", mass_kg=0.14,
                       description="Hip servo pair, pelvis plate and waist servo")
hips.part("hip_servos", servo_black, servo(16, 30, 14), origin_mm=(0, 0, 0))
hips.part("hip_axle", horn, hub(14, 44, axis="Y"), origin_mm=(0, -22, 0))
hips.part("pelvis_plate", alu, plate(40, 36, 3), origin_mm=(0, 0, 9.5))
hips.part("waist_servo", servo_black, servo(20, 24, 14), origin_mm=(0, 0, 18))
hips.part("waist_horn", horn, hub(16, 5), origin_mm=(0, 0, 25))

# --- Chest: two plates on standoffs, battery and controller between them,
# shoulder servos and the neck servo on top.
spine = robot.component("spine", mass_kg=0.14,
                        description="Chest frame with battery, controller, shoulder and neck servos")
spine.part("waist_hub", horn, hub(16, 4))
spine.part("base_plate", alu, plate(36, 40, 3), origin_mm=(0, 0, 5.5))
spine.part("standoffs", alu, standoffs(28, 32, 42), origin_mm=(0, 0, 7))
spine.part("battery", rubber, block(18, 34, 12, 2), origin_mm=(0, 0, 14))
spine.part("controller", pcb, plate(26, 30, 2, hole_mm=1.6, pitch_mm=20), origin_mm=(0, 0, 30))
spine.part("top_plate", alu, plate(36, 72, 3), origin_mm=(0, 0, 50.5))
spine.part("neck_servo", servo_black, servo(16, 20, 12), origin_mm=(0, 0, 57))
spine.part("neck_horn", horn, hub(14, 3), origin_mm=(0, 0, 63))
for side, sign in (("left", 1), ("right", -1)):
    spine.part(f"{side}_shoulder_servo", servo_black, servo(20, 16, 14, ear_at=0.5),
               origin_mm=(0, sign * 26, 58))
    spine.part(f"{side}_shoulder_horn", horn, hub(14, 14, axis="Y"),
               origin_mm=(0, sign * 34, 58), rotation_deg=(0, 0, 0 if sign > 0 else 180))
robot.joint("waist", hips, spine, pivot_mm=(0, 0, 30), axis=(0, 0, 1), limits_deg=(-60, 60),
            motion="turn", description="Chest twists left/right on the pelvis")

# --- Sensor head on a neck bracket.
head = robot.component("skull", mass_kg=0.06, description="Sensor head with two cameras")
head.part("neck_hub", horn, hub(14, 4))
head.part("neck_bracket", alu, block(12, 20, 8, 1), origin_mm=(0, 0, 8))
head.part("head", alu, sensor_head(40, 52, 32), origin_mm=(0, 0, 12))
robot.joint("neck", spine, head, pivot_mm=(0, 0, 66), axis=(0, 0, 1), limits_deg=(-70, 70),
            motion="turn", description="Head turns left/right")

SG90 = ("SG90 micro servo (typical 1.8 kgf·cm)", 0.176, 600, 9)
MG90S = ("MG90S (typical 2.2 kgf·cm)", 0.216, 600, 13.4)
MG996R = ("MG996R (typical 10 kgf·cm)", 0.98, 350, 55)
robot.servo("waist", *MG90S)
robot.servo("neck", *SG90)

for side, sign in (("left", 1), ("right", -1)):
    Side = side.capitalize()
    upper = robot.component(f"{side}_upper_arm", mass_kg=0.025,
                            description=f"{Side} upper arm: horn bracket and strut")
    side_hub(upper, sign)
    upper.part("bracket", alu, block(20, 3, 20, 1), origin_mm=(0, sign * 5.5, -2))
    upper.part("strut", alu, strut(12, 12, 36), origin_mm=(0, sign * 9, -28))
    forearm = robot.component(f"{side}_forearm", mass_kg=0.02,
                              description=f"{Side} elbow servo, forearm strut and gripper")
    forearm.part("elbow_servo", servo_black, servo(12, 12, 16), origin_mm=(0, 0, -8))
    forearm.part("strut", alu, strut(10, 10, 18), origin_mm=(0, 0, -25))
    forearm.part("gripper", alu, gripper(), origin_mm=(0, 0, -34))

    thigh = robot.component(f"{side}_thigh", mass_kg=0.045,
                            description=f"{Side} thigh: horn bracket and strut")
    side_hub(thigh, sign)
    thigh.part("bracket", alu, block(22, 3, 22, 1), origin_mm=(0, sign * 5.5, -3))
    thigh.part("strut", alu, strut(14, 14, 34), origin_mm=(0, sign * 9, -29))
    shin = robot.component(f"{side}_shin", mass_kg=0.035,
                           description=f"{Side} knee servo and shin strut")
    shin.part("knee_servo", servo_black, servo(14, 14, 18), origin_mm=(0, 0, -9))
    shin.part("strut", alu, strut(12, 12, 22), origin_mm=(0, 0, -29))
    foot = robot.component(f"{side}_foot", mass_kg=0.03, foot=True,
                           description=f"{Side} foot: ankle servo on a sole plate")
    foot.part("ankle_servo", servo_black, servo(12, 14, 9, ear_mm=3), origin_mm=(0, 0, -4.5))
    foot.part("sole", rubber, foot_plate(), origin_mm=(0, 0, -14))

    robot.joint(f"{side}_shoulder", spine, upper, pivot_mm=(0, sign * 48, 58), axis=(0, -1, 0),
                limits_deg=(-60, 130), description="Arm swings forward (positive) and back")
    robot.joint(f"{side}_elbow", upper, forearm, pivot_mm=(0, sign * 9, -46), axis=(0, -1, 0),
                limits_deg=(0, 130), description="Forearm bends forward (positive)")
    robot.joint(f"{side}_hip", hips, thigh, pivot_mm=(0, sign * 22, 0), axis=(0, -1, 0),
                limits_deg=(-45, 100), description="Leg swings forward (positive) and back")
    robot.joint(f"{side}_knee", thigh, shin, pivot_mm=(0, sign * 9, -46), axis=(0, 1, 0),
                limits_deg=(0, 120), description="Knee bends; the shin swings back (positive)")
    robot.joint(f"{side}_ankle", shin, foot, pivot_mm=(0, 0, -40), axis=(0, -1, 0),
                limits_deg=(-40, 60),
                description="Ankle pitch; positive lifts the toe (flat feet: ankle = knee - hip)")
    robot.servo(f"{side}_shoulder", *MG90S)
    robot.servo(f"{side}_elbow", *SG90)
    for joint in ("hip", "knee", "ankle"):
        robot.servo(f"{side}_{joint}", *MG996R)

robot.motion("wave_hello", [
    (0.0, {"right_shoulder": 0, "right_elbow": 0}),
    (0.6, {"right_shoulder": 100, "right_elbow": 20}),
    (0.9, {"right_elbow": 70}),
    (1.2, {"right_elbow": 20}),
    (1.5, {"right_elbow": 70}),
    (1.8, {"right_elbow": 20}),
    (2.4, {"right_shoulder": 0, "right_elbow": 0}),
], description="Raise the right arm and wave the forearm")
robot.motion("look_around", [
    (0.0, {"neck": 0}), (0.7, {"neck": 60}), (1.6, {"neck": -60}), (2.2, {"neck": 0}),
], description="Turn the head left and right")
robot.motion("twist", [
    (0.0, {"waist": 0, "left_shoulder": 0, "right_shoulder": 0}),
    (0.8, {"waist": 40, "left_shoulder": -30, "right_shoulder": 30}),
    (1.6, {"waist": -40, "left_shoulder": 30, "right_shoulder": -30}),
    (2.4, {"waist": 0, "left_shoulder": 0, "right_shoulder": 0}),
], description="Twist the chest at the waist, arms swinging")
robot.motion("arms_swing", [
    (0.0, {"left_shoulder": 0, "right_shoulder": 0}),
    (0.5, {"left_shoulder": 35, "right_shoulder": -35}),
    (1.0, {"left_shoulder": -35, "right_shoulder": 35}),
    (1.5, {"left_shoulder": 0, "right_shoulder": 0}),
], description="Swing both arms in opposition, as when walking")


def legs(hip, knee):
    """Both legs bent with flat feet (ankle = knee - hip)."""
    return {f"{s}_{j}": a for s in ("left", "right")
            for j, a in (("hip", hip), ("knee", knee), ("ankle", knee - hip))}


robot.motion("squat", [(0.0, legs(0, 0)), (1.0, legs(35, 70)), (2.0, legs(0, 0))],
             description="Bend hips and knees to crouch, then stand")

# PID gains scale with each servo's torque rating (starting values to tune).
for name, (_, torque, _, _) in [("waist", MG90S), ("neck", SG90)] + [
    (f"{s}_{j}", rating) for s in ("left", "right")
    for j, rating in (("shoulder", MG90S), ("elbow", SG90), ("hip", MG996R),
                      ("knee", MG996R), ("ankle", MG996R))
]:
    robot.pid(name, kp=4 * torque, ki=2 * torque, kd=0.2 * torque)

# The playground the robot stands in (world.py).
import world  # noqa: E402,F401
