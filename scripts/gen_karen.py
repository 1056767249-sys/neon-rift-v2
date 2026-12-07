"""Draw Karen frame by frame from a joint-angle skeleton.

Run/walk/jump follow the classic contact-down-passing-up key poses used by
traditional animation, then get mirror-blended so one authored half-step yields
a full stride.
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from pixel_rig import (  # noqa: E402
    BOOT,
    CYAN,
    GLOVE,
    HAIR,
    JACKET,
    LENS,
    MAGENTA,
    METAL,
    OUTLINE,
    PANTS,
    SHIRT,
    SKIN,
    YELLOW,
    Arm,
    Canvas,
    Frame,
    Leg,
    Pose,
    down,
    fade,
    glow_outline,
    lerp_pose,
    mirror_pose,
    strip,
    up,
)

# --- proportions, in model pixels -------------------------------------------
# Q-version proportions: the head is a little over 40% of the body height.
W, H = 56, 96
GROUND = 88.0
CX = 28.0
ANKLE_H = 3.5
SHIN = 10.0
THIGH = 9.0
TORSO = 23.0
HEAD_CY = 31.5
HEAD_RX = 11.2
HEAD_RY = 14.0
HEAD_SCALE = 1.48


def shade(tones, k):
    """Darken/lighten a tone triple, for the far-side limbs."""
    return tuple(tuple(int(c * k) for c in t[:3]) + (t[3],) for t in tones)


def hip_point(p: Pose):
    return (CX + p.hip_dx, GROUND - ANKLE_H - SHIN - THIGH + p.hip_dy + p.crouch)


def torso_frame(p: Pose):
    hip = hip_point(p)
    shoulder = up(hip, p.torso, TORSO)
    return hip, shoulder, Frame(shoulder, p.torso)


def draw_leg(cv: Canvas, hip, leg: Leg, tones, side_dx: float, boot_tones, knee_pad=True):
    hip = (hip[0] + side_dx, hip[1])
    knee = down(hip, leg.thigh, THIGH)
    ankle = down(knee, leg.thigh + leg.knee, SHIN)
    # Thigh and shin read as one trouser leg with a knee joint.
    cv.capsule(hip, knee, 5.8, tones)
    cv.capsule(knee, ankle, 5.0, tones)
    if knee_pad:
        cv.ellipse(knee[0], knee[1] + 1.0, 3.8, 3.2, METAL[1], OUTLINE)
        cv.ellipse(knee[0] - 0.8, knee[1] + 0.2, 1.6, 1.2, METAL[2], None)
    draw_boot(cv, ankle, leg, boot_tones)
    return ankle


def draw_boot(cv: Canvas, ankle, leg: Leg, tones):
    """Chunky sneaker lying along the ground, toe following the ankle pitch."""
    fa = leg.thigh + leg.knee + leg.foot
    ang = 90.0 + fa * 0.55
    rad = math.radians(ang)
    fwd = (math.sin(rad), math.cos(rad))
    thick = (-fwd[1], fwd[0])

    def at(along, up):
        return (ankle[0] + fwd[0] * along + thick[0] * up,
                ankle[1] + fwd[1] * along + thick[1] * up)

    # Sole, then the upper, so the dark sole reads as a separate band.
    sole = [at(-3.0, -3.0), at(10.4, -2.8), at(10.6, -0.6), at(-3.0, -0.8)]
    cv.poly(sole, tones[0], None)
    upper = [at(-2.8, -1.0), at(8.8, -0.8), at(9.8, 1.8), at(7.4, 3.0), at(-2.6, 3.2)]
    cv.poly(upper, tones[1])
    # Toe cap and lace panel
    cv.poly([at(6.0, -0.6), at(8.8, -0.4), at(9.6, 1.6), at(5.8, 2.8)], tones[2], None)
    cv.poly([at(-3.0, -0.8), at(10.6, -0.6), at(10.6, 0.2), at(-3.0, 0.0)], tones[2], None)
    cv.poly([at(-2.8, 2.4), at(7.4, 2.6), at(7.4, 3.2), at(-2.6, 3.2)], tones[0], None)
    cv.poly([at(0.4, 0.2), at(5.0, 0.4), at(5.0, 1.8), at(0.4, 2.0)], tones[2], None)
    # Ankle collar and a neon tab, straight from the concept sheet.
    cv.capsule(at(-1.4, 0.4), at(-1.4, 3.8), 2.8, tones)
    cv.dot(at(1.0, 3.0)[0], at(1.0, 3.0)[1], 1.0, YELLOW[2])


def draw_torso(cv: Canvas, p: Pose, hip, shoulder, frame: Frame):
    """Teal bomber jacket over a black tee, with the reference sheet's trims."""
    n = frame.n
    hip_w, waist_w, chest_w, shoulder_w = 9.4, 9.2, 11.4, 12.6

    def pt(u, v):
        return (hip[0] + frame.axis[0] * u + n[0] * v, hip[1] + frame.axis[1] * u + n[1] * v)

    # Jacket body
    body = [
        pt(0, -hip_w),
        pt(TORSO * 0.55, -chest_w),
        pt(TORSO, -shoulder_w),
        pt(TORSO - 1.5, shoulder_w + 1.0),
        pt(TORSO * 0.55, chest_w + 0.6),
        pt(0, hip_w),
    ]
    cv.poly(body, JACKET[1])
    # Lit left edge and shadowed right edge give the jacket volume.
    cv.poly(
        [pt(TORSO * 0.6, -chest_w + 1.2), pt(TORSO - 1.0, -shoulder_w + 1.0),
         pt(TORSO - 1.0, -shoulder_w + 3.2), pt(TORSO * 0.55, -chest_w + 3.6)],
        JACKET[2], None,
    )
    cv.poly(
        [pt(TORSO * 0.55, chest_w + 0.6), pt(TORSO - 1.5, shoulder_w + 1.0),
         pt(TORSO - 1.5, shoulder_w - 1.2), pt(TORSO * 0.55, chest_w - 1.6)],
        JACKET[0], None,
    )

    # Open front: black tee wedge from collar to hem.
    tee = [pt(TORSO - 1.0, -2.4), pt(TORSO - 1.0, 2.6), pt(1.0, 3.0), pt(1.0, -3.0)]
    cv.poly(tee, SHIRT[1], None)
    cv.poly([pt(TORSO - 1.0, 0.4), pt(1.0, 0.6), pt(1.0, 2.2), pt(TORSO - 1.0, 1.8)], SHIRT[0], None)

    # Collar wings
    cv.poly([pt(TORSO - 0.6, -2.0), pt(TORSO - 4.0, -3.4), pt(TORSO - 4.2, -1.2)], JACKET[2])
    cv.poly([pt(TORSO - 0.6, 2.0), pt(TORSO - 4.0, 3.4), pt(TORSO - 4.2, 1.2)], JACKET[0])

    # Chest pocket with a magenta tab, and a shoulder patch.
    cv.poly(
        [pt(TORSO * 0.62, 2.0), pt(TORSO * 0.62, 6.4), pt(TORSO * 0.38, 6.6), pt(TORSO * 0.38, 2.2)],
        JACKET[0], OUTLINE,
    )
    cv.poly(
        [pt(TORSO * 0.60, 5.2), pt(TORSO * 0.60, 6.2), pt(TORSO * 0.40, 6.4), pt(TORSO * 0.40, 5.4)],
        MAGENTA[1], None,
    )
    cv.poly(
        [pt(TORSO * 0.86, -7.0), pt(TORSO * 0.86, -4.2), pt(TORSO * 0.70, -4.4), pt(TORSO * 0.70, -7.0)],
        YELLOW[1], OUTLINE,
    )

    # Utility belt and buckle
    belt = [pt(-0.6, -7.2), pt(2.0, -7.0), pt(2.0, 7.0), pt(-0.6, 7.2)]
    cv.poly(belt, METAL[0], OUTLINE)
    cv.poly([pt(-0.4, -2.2), pt(-0.4, 2.2), pt(1.8, 2.2), pt(1.8, -2.2)], METAL[2], OUTLINE)
    cv.poly([pt(0.1, 1.4), pt(0.1, 2.0), pt(1.4, 2.0), pt(1.4, 1.4)], MAGENTA[1], None)
    # Hip pouches
    cv.poly([pt(-0.4, 3.2), pt(2.4, 3.4), pt(2.2, 6.4), pt(-0.2, 6.2)], PANTS[1], OUTLINE)
    cv.poly([pt(-0.4, -6.4), pt(2.4, -6.2), pt(2.6, -3.4), pt(-0.2, -3.6)], PANTS[1], OUTLINE)


def draw_arm(cv: Canvas, p: Pose, shoulder, arm: Arm, tones, glove_tones, sleeve=True):
    a1 = arm.shoulder
    elbow = down(shoulder, a1, 8.4)
    wrist = down(elbow, a1 + arm.elbow, 7.4)
    if sleeve:
        cv.capsule(shoulder, elbow, 4.6, tones)  # jacket sleeve
        cv.capsule(elbow, wrist, 3.4, glove_tones)
    else:
        cv.capsule(shoulder, elbow, 2.8, glove_tones)
        cv.capsule(elbow, wrist, 2.4, glove_tones)
    # glove cuff and fist
    cv.dot(wrist[0], wrist[1], 3.6, glove_tones[1])
    cv.dot(wrist[0] - 0.8, wrist[1] - 0.8, 2.0, glove_tones[2])
    return wrist, elbow


def draw_head(cv: Canvas, p: Pose, neck, neck_ang):
    """Chibi head: oversized hair mass, wide visor, tiny nose and mouth."""
    center = up(neck, p.head + neck_ang, 12.4)
    center = (center[0] + p.head_dx, center[1] + p.head_dy)
    f = Frame(center, p.head + neck_ang)

    def pt(u, v):
        return f.pt(u, v)

    # Short, thick neck that the big head sits on.
    cv.capsule((neck[0], neck[1] - 0.5), (center[0], center[1] - 9.5), 4.4, SKIN)
    # Hair mass, wider than the face so the silhouette reads as a bob.
    cv.ellipse(center[0], center[1] - 1.2, 13.8, 16.4, HAIR[1])
    # Face
    cv.ellipse(center[0], center[1] + 3.6, 11.0, 13.4, SKIN[1])
    cv.ellipse(center[0] - 2.6, center[1] + 0.8, 5.6, 5.8, SKIN[2], None)
    # Jaw shadow on the back side
    cv.poly([pt(-5.2, 5.0), pt(-7.6, 7.6), pt(-9.0, 3.4), pt(-6.0, -0.6)], SKIN[0], None)

    # Goggle strap around the back of the head
    cv.capsule(pt(3.0, 13.6), pt(3.0, -10.4), 2.1, METAL)
    # Wide visor shell, 9px tall
    cv.poly([pt(8.4, -12.4), pt(8.4, 12.4), pt(-1.4, 12.0), pt(-1.4, -12.8)], OUTLINE, None)
    cv.poly([pt(7.6, -11.0), pt(7.6, 11.0), pt(-0.6, 10.6), pt(-0.6, -11.4)], METAL[0], None)
    # Lenses: the front lens is larger because of the three-quarter view
    fx, fy = pt(3.4, -6.6)
    bx, by = pt(3.4, 5.4)
    cv.ellipse(fx, fy, 5.0, 3.9, LENS[1])
    cv.ellipse(bx, by, 4.2, 3.5, LENS[1])
    cv.ellipse(fx + 0.8, fy + 1.8, 2.8, 1.9, LENS[0], None)
    cv.ellipse(bx + 0.6, by + 1.6, 2.2, 1.6, LENS[0], None)
    cv.dot(fx - 2.0, fy - 1.8, 1.8, LENS[2])
    cv.dot(bx - 1.6, by - 1.4, 1.4, LENS[2])
    # Bridge ridge and temple clamp
    cv.poly([pt(4.6, -0.8), pt(4.6, 0.8), pt(0.6, 0.8), pt(0.6, -0.8)], METAL[2], None)
    cv.poly([pt(1.6, -12.6), pt(1.6, -10.0), pt(-0.6, -9.8), pt(-0.6, -12.8)], MAGENTA[1], None)

    # Nose, mouth and blush under the visor
    nx, ny = pt(-4.8, -9.4)
    cv.dot(nx, ny, 1.1, SKIN[0])
    cv.poly([pt(-8.0, -6.6), pt(-8.0, -5.2), pt(-11.0, -5.6), pt(-11.0, -7.0)], (150, 62, 74, 255), None)
    mx, my = pt(-3.8, -7.2)
    cv.dot(mx, my, 1.6, (226, 150, 140, 255))

    draw_hair(cv, p, center, f, neck_ang)
    # Headset pod and antenna
    cv.capsule(pt(2.0, 13.4), pt(3.6, 15.6), 1.9, METAL)
    ax, ay = pt(3.9, 16.6)
    cv.dot(ax, ay, 1.7, MAGENTA[1])


def draw_hair(cv: Canvas, p: Pose, center, f: Frame, neck_ang):
    """Spiky chibi bob: fringe above the visor, locks that hug the cheeks."""
    S = 1.40

    def pt(u, v):
        return f.pt(u * S, v * S)

    # Fringe sits on the visor rim, never over the lenses.
    cv.poly([
        pt(9.6, -6.4), pt(9.4, 0.6), pt(7.8, 3.6), pt(8.2, 5.2),
        pt(6.2, 6.6), pt(5.8, 3.4), pt(4.2, 5.8), pt(4.4, -3.6),
    ], HAIR[1])
    cv.poly([pt(9.0, -4.4), pt(8.8, 0.6), pt(7.4, 2.6), pt(6.2, 1.0), pt(5.0, -2.0)], HAIR[2], None)
    # Side locks: front one is short, back one drops to the jaw.
    cv.poly([pt(2.4, 7.4), pt(-1.4, 7.8), pt(-2.8, 4.4), pt(-1.6, 1.2), pt(0.2, 4.2)], HAIR[1])
    cv.poly([pt(2.4, -7.6), pt(-1.0, -8.2), pt(-2.4, -5.2), pt(-1.4, -2.0), pt(0.2, -4.6)], HAIR[0])
    # Two short spikes at the back of the skull.
    cv.poly([pt(-1.6, 6.2), pt(-4.6, 7.8), pt(-4.2, 4.0), pt(-6.2, 2.2)], HAIR[0])
    cv.poly([pt(-1.8, -6.2), pt(-4.8, -7.8), pt(-4.4, -4.0), pt(-6.4, -2.2)], HAIR[0])
    # Crown highlight
    cv.poly([pt(7.8, -2.0), pt(7.0, 2.4), pt(5.2, 4.2), pt(5.8, -0.6)], HAIR[2], None)


def draw_karen(p: Pose, show_gun=False) -> "Image.Image":
    cv = Canvas(W, H)
    hip = hip_point(p)
    torso_shoulder = up(hip, p.torso, TORSO)
    frame = Frame(torso_shoulder, p.torso)
    neck = up(torso_shoulder, p.torso, 2.0)
    neck_ang = p.torso

    far = shade(PANTS, 0.72)
    far_boot = shade(BOOT, 0.72)
    far_glove = shade(GLOVE, 0.72)

    # Far limbs behind the body
    n = frame.n
    far_shoulder = (torso_shoulder[0] + n[0] * 9.4, torso_shoulder[1] + n[1] * 9.4 + 1.8)
    near_shoulder = (torso_shoulder[0] - n[0] * 9.4, torso_shoulder[1] - n[1] * 9.4 + 1.8)
    draw_leg(cv, (hip[0], hip[1]), p.far_leg, far, -1.4, far_boot)
    draw_arm(cv, p, far_shoulder, p.far_arm, shade(JACKET, 0.70), far_glove)

    # Near leg, then body, then near arm on top
    draw_leg(cv, (hip[0], hip[1]), p.near_leg, PANTS, 1.2, BOOT)
    draw_torso(cv, p, hip, torso_shoulder, frame)
    draw_head(cv, p, neck, neck_ang)
    wrist, _ = draw_arm(cv, p, near_shoulder, p.near_arm, JACKET, GLOVE)
    if show_gun:
        draw_pulse(cv, wrist, p.near_arm.shoulder + p.near_arm.elbow)
    return cv.resolve()


def draw_pulse(cv: Canvas, hand, ang):
    """Compact pulse pistol held in the near fist."""
    f = Frame(hand, ang - 90.0)
    f.axis = (-f.axis[0], -f.axis[1])

    def pt(u, v):
        return (hand[0] + f.axis[0] * u + f.n[0] * v, hand[1] + f.axis[1] * u + f.n[1] * v)

    cv.poly([pt(-1.0, -2.6), pt(7.5, -2.8), pt(7.5, 2.6), pt(-1.0, 2.4)], METAL[0])
    cv.poly([pt(0.4, -2.0), pt(6.2, -2.2), pt(6.2, 0.4), pt(0.4, 0.6)], METAL[2], None)
    cv.poly([pt(6.6, -2.2), pt(7.6, -2.2), pt(7.6, 2.0), pt(6.6, 2.0)], CYAN[1], OUTLINE)
    cv.poly([pt(-1.2, 1.6), pt(1.6, 1.8), pt(1.2, 4.6), pt(-1.6, 4.2)], METAL[0], OUTLINE)
    cv.dot(pt(2.0, 4.0)[0], pt(2.0, 4.0)[1], 0.8, MAGENTA[1])


# --- pose library -----------------------------------------------------------

def idle_poses() -> list[Pose]:
    base = Pose(
        torso=2.5,
        head=-1.0,
        near_leg=Leg(-2.0, 3.0, 1.0),
        far_leg=Leg(3.0, 2.0, -2.0),
        near_arm=Arm(6.0, 12.0),
        far_arm=Arm(-4.0, 14.0),
    )
    frames = []
    for i in range(4):
        t = [0.0, 0.45, 1.0, 0.45][i]
        breath = Pose(
            hip_dy=-0.8 * t,
            hip_dx=-0.4 * t,
            torso=2.5 - 0.8 * t,
            head=-1.0 + 0.6 * t,
            near_leg=Leg(-2.0, 3.0 + 1.0 * t, 1.0),
            far_leg=Leg(3.0, 2.0 + 0.6 * t, -2.0),
            near_arm=Arm(6.0 - 1.5 * t, 12.0 + 2.0 * t),
            far_arm=Arm(-4.0 + 1.0 * t, 14.0 + 1.5 * t),
        )
        frames.append(lerp_pose(base, breath, 1.0 if i in (1, 3) else t))
    return frames


def step_poses() -> list[Pose]:
    """Four key poses of one step, near leg leading."""
    contact = Pose(
        hip_dy=1.2,
        torso=7.0,
        head=-5.0,
        near_leg=Leg(-26.0, 10.0, 8.0),
        far_leg=Leg(30.0, -48.0, 22.0),
        near_arm=Arm(-34.0, -78.0),
        far_arm=Arm(38.0, -74.0),
    )
    down = Pose(
        hip_dy=3.0,
        torso=9.0,
        head=-7.0,
        near_leg=Leg(-8.0, 24.0, 6.0),
        far_leg=Leg(16.0, -92.0, 34.0),
        near_arm=Arm(-18.0, -76.0),
        far_arm=Arm(24.0, -80.0),
    )
    passing = Pose(
        hip_dy=0.4,
        torso=6.0,
        head=-4.5,
        near_leg=Leg(6.0, 8.0, 2.0),
        far_leg=Leg(-4.0, -104.0, 26.0),
        near_arm=Arm(2.0, -74.0),
        far_arm=Arm(4.0, -82.0),
    )
    lift = Pose(
        hip_dy=-2.6,
        torso=5.0,
        head=-3.5,
        near_leg=Leg(24.0, 4.0, -10.0),
        far_leg=Leg(-30.0, -58.0, 12.0),
        near_arm=Arm(24.0, -76.0),
        far_arm=Arm(-26.0, -78.0),
    )
    return [contact, down, passing, lift]


def run_frames() -> list[Pose]:
    keys = step_poses()
    poses = list(keys) + [mirror_pose(k) for k in keys]
    return poses


def walk_frames() -> list[Pose]:
    contact = Pose(
        hip_dy=0.6, torso=3.0, head=-2.0,
        near_leg=Leg(-18.0, 4.0, 10.0), far_leg=Leg(18.0, -18.0, 16.0),
        near_arm=Arm(-14.0, -18.0), far_arm=Arm(16.0, -22.0),
    )
    down = Pose(
        hip_dy=2.0, torso=4.0, head=-3.0,
        near_leg=Leg(-6.0, 16.0, 6.0), far_leg=Leg(8.0, -34.0, 22.0),
        near_arm=Arm(-6.0, -16.0), far_arm=Arm(8.0, -20.0),
    )
    passing = Pose(
        hip_dy=0.0, torso=3.0, head=-2.0,
        near_leg=Leg(8.0, 6.0, 0.0), far_leg=Leg(-10.0, -44.0, 12.0),
        near_arm=Arm(4.0, -14.0), far_arm=Arm(-4.0, -18.0),
    )
    lift = Pose(
        hip_dy=-0.8, torso=2.5, head=-1.5,
        near_leg=Leg(16.0, 2.0, -6.0), far_leg=Leg(-16.0, -26.0, 8.0),
        near_arm=Arm(10.0, -12.0), far_arm=Arm(-10.0, -16.0),
    )
    keys = [contact, down, passing, lift]
    return keys + [mirror_pose(k) for k in keys]


def jump_poses() -> list[Pose]:
    crouch = Pose(
        hip_dy=5.0, torso=12.0, head=-9.0,
        near_leg=Leg(-14.0, 42.0, 12.0), far_leg=Leg(12.0, 40.0, 10.0),
        near_arm=Arm(-28.0, -40.0), far_arm=Arm(-30.0, -36.0),
    )
    launch = Pose(
        hip_dy=-4.0, torso=4.0, head=-3.0,
        near_leg=Leg(10.0, 4.0, -18.0), far_leg=Leg(-6.0, 10.0, -16.0),
        near_arm=Arm(46.0, -20.0), far_arm=Arm(40.0, -24.0),
    )
    rise = Pose(
        hip_dy=-3.0, torso=6.0, head=-4.0,
        near_leg=Leg(-22.0, 30.0, 6.0), far_leg=Leg(16.0, 46.0, 4.0),
        near_arm=Arm(34.0, -46.0), far_arm=Arm(30.0, -50.0),
    )
    apex = Pose(
        hip_dy=-1.0, torso=4.0, head=-3.0,
        near_leg=Leg(-10.0, 44.0, 2.0), far_leg=Leg(8.0, 50.0, 0.0),
        near_arm=Arm(20.0, -54.0), far_arm=Arm(16.0, -56.0),
    )
    fall = Pose(
        hip_dy=-1.0, torso=2.0, head=-1.0,
        near_leg=Leg(-16.0, 16.0, 10.0), far_leg=Leg(6.0, 22.0, 8.0),
        near_arm=Arm(-6.0, -30.0), far_arm=Arm(-4.0, -28.0),
    )
    return [crouch, launch, rise, apex, fall]


def dash_poses() -> list[Pose]:
    a = Pose(
        hip_dy=4.0, torso=18.0, head=-14.0,
        near_leg=Leg(-30.0, 26.0, 16.0), far_leg=Leg(34.0, -40.0, 20.0),
        near_arm=Arm(-42.0, -30.0), far_arm=Arm(20.0, -60.0),
    )
    b = Pose(
        hip_dy=1.0, torso=22.0, head=-17.0,
        near_leg=Leg(-40.0, 14.0, 12.0), far_leg=Leg(44.0, -70.0, 24.0),
        near_arm=Arm(-50.0, -24.0), far_arm=Arm(34.0, -70.0),
    )
    c = Pose(
        hip_dy=2.0, torso=20.0, head=-16.0,
        near_leg=Leg(-20.0, 18.0, 14.0), far_leg=Leg(24.0, -96.0, 26.0),
        near_arm=Arm(-40.0, -28.0), far_arm=Arm(16.0, -66.0),
    )
    return [a, b, c, b]


def main():
    out = Path(__file__).parent.parent / "assets" / "sprites"
    out.mkdir(parents=True, exist_ok=True)
    preview = Path(__file__).parent.parent / ".preview"

    idle = [glow_outline(draw_karen(p)) for p in idle_poses()]
    run = [glow_outline(draw_karen(p, show_gun=True)) for p in run_frames()]
    walk = [glow_outline(draw_karen(p, show_gun=True)) for p in walk_frames()]
    jump = [glow_outline(draw_karen(p, show_gun=True)) for p in jump_poses()]
    dash = [glow_outline(draw_karen(p, show_gun=True)) for p in dash_poses()]

    strip(idle, preview / "karen_idle.png")
    strip(run, preview / "karen_run.png")
    strip(walk, preview / "karen_walk.png")
    strip(jump, preview / "karen_jump.png")
    strip(dash, preview / "karen_dash.png")
    print("idle", len(idle), "run", len(run), "walk", len(walk), "jump", len(jump), "dash", len(dash))


if __name__ == "__main__":
    main()
