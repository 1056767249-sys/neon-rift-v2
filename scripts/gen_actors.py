"""Build every actor's animation sheets from the Q-version rig.

Each actor is a Build (proportions) + Style (palette, hair, gear) + a pose track.
Poses follow real human locomotion: contact, down, passing and up for the stride,
tuck and reach for the jump, and mirrored halves so one authored step becomes a
full cycle.
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from PIL import Image  # noqa: E402

import rig  # noqa: E402
from rig import (  # noqa: E402
    BOOT,
    CYAN,
    GLOVE,
    HAIR,
    JACKET,
    LENS,
    MAGENTA,
    METAL,
    ORANGE,
    OUTLINE,
    PANTS,
    RED,
    SHIRT,
    SKIN,
    TOXIC,
    VIOLET,
    YELLOW,
    Arm,
    Build,
    Canvas,
    Frame,
    Leg,
    Pose,
    Style,
    dim,
    draw_arm,
    draw_front_arm,
    draw_front_head,
    draw_front_leg,
    draw_front_torso,
    draw_head,
    draw_leg,
    draw_torso,
    fade,
    lerp_pose,
    mirror_pose,
)

OUT = Path(__file__).parent.parent / "assets" / "sprites"
PREVIEW = Path(__file__).parent.parent / ".preview"


def compose(b: Build, s: Style, pose: Pose, weapon: str | None = None) -> Image.Image:
    """Front-view frame: far limbs, body, near limbs, head, then held gear."""
    cv = Canvas(b.width, b.height)

    if s.back_extra:
        s.back_extra(cv, b, s, pose)

    draw_front_leg(cv, b, s, pose, pose.far_leg, -1.0, far=True)
    draw_front_arm(cv, b, s, pose, pose.far_arm, -1.0, far=True)
    draw_front_torso(cv, b, s, pose)
    draw_front_leg(cv, b, s, pose, pose.near_leg, 1.0)
    shoulder = (b.cx + pose.hip_dx, b.hip_y + pose.hip_dy - b.torso)
    draw_front_head(cv, b, s, pose, shoulder)
    wrist = draw_front_arm(cv, b, s, pose, pose.near_arm, 1.0)
    if weapon and s.arm_extra:
        s.arm_extra(cv, b, s, pose, wrist, weapon)
    return cv.resolve(rim=s.rim)




KAREN_BUILD = Build(width=64, height=100, ground=96.0, cx=32.0,
                    ankle=4.0, shin=12.0, thigh=10.0, torso=24.0,
                    head_w=13.0, head_h=15.0, head_lift=12.4,
                    leg_r=5.6, arm_r=4.3, arm_upper=10.0, arm_lower=8.0,
                    shoulder_r=11.8, hip_r=9.8)

KAREN_STYLE = Style(
    hair=HAIR, skin=SKIN, coat=JACKET, shirt=SHIRT, pants=PANTS,
    boots=BOOT, gloves=GLOVE, accent=MAGENTA, trim=YELLOW,
    rim=(96, 240, 244), visor=LENS, hair_style="bob",
)


def karen_headset(cv, b, s, center, f, k):
    """Earpiece with a mic boom and a whip antenna, her own bit of kit."""
    px, py = f.pt(-1.0 * k, 12.0 * k)
    cv.capsule((px, py), (px - 2.0, py + 3.6), 1.7 * k, METAL)
    cv.dot(px - 2.4, py + 4.2, 1.8 * k, MAGENTA[1])
    ax, ay = f.pt(0.6 * k, 15.0 * k)
    cv.capsule((px - 0.4, py - 0.6), (ax, ay), 0.7 * k, METAL)
    cv.dot(ax, ay, 1.3 * k, MAGENTA[2])


KAREN_STYLE.head_extra = karen_headset


def karen_gun(cv, b, s, pose, wrist, weapon):
    """Pistol held muzzle-up beside the hip, aimed along the screen."""
    hold = (wrist[0] + 2.0, wrist[1] - 1.0)

    if weapon == "scatter":
        body = [(hold[0] - 2.0, hold[1] - 3.4), (hold[0] + 9.0, hold[1] - 3.8),
                (hold[0] + 9.0, hold[1] + 3.0), (hold[0] - 2.0, hold[1] + 2.6)]
        tip = 7.6
    elif weapon == "rail":
        body = [(hold[0] - 2.2, hold[1] - 2.8), (hold[0] + 13.0, hold[1] - 3.0),
                (hold[0] + 13.0, hold[1] + 2.6), (hold[0] - 2.2, hold[1] + 2.4)]
        tip = 11.6
    else:
        body = [(hold[0] - 2.0, hold[1] - 3.0), (hold[0] + 8.0, hold[1] - 3.2),
                (hold[0] + 8.0, hold[1] + 2.8), (hold[0] - 2.0, hold[1] + 2.4)]
        tip = 6.6
    cv.poly(body, METAL[0])
    cv.poly([(hold[0] + 0.4, hold[1] - 2.2), (hold[0] + 6.0, hold[1] - 2.4),
             (hold[0] + 6.0, hold[1] + 0.4), (hold[0] + 0.4, hold[1] + 0.6)], METAL[2], None)
    cv.poly([(hold[0] + tip, hold[1] - 2.4), (hold[0] + tip + 1.6, hold[1] - 2.4),
             (hold[0] + tip + 1.6, hold[1] + 2.2), (hold[0] + tip, hold[1] + 2.2)], CYAN[1])
    cv.poly([(hold[0] - 2.0, hold[1] + 1.6), (hold[0] + 1.6, hold[1] + 1.8),
             (hold[0] + 1.2, hold[1] + 4.8), (hold[0] - 2.4, hold[1] + 4.4)], METAL[0])
    cv.dot(hold[0] + 2.0, hold[1] + 4.2, 0.9, MAGENTA[1])




def karen_idle() -> list[Pose]:
    """Weight settles from one hip to the other, with a slow breath."""
    frames = []
    for i in range(4):
        t = [0.0, 0.5, 1.0, 0.5][i]
        frames.append(Pose(
            hip_dy=-0.9 * t,
            hip_dx=-0.5 * t,
            torso=2.0 + 0.6 * t,
            head=0.0,
            head_dx=0.4 * t,
            near_leg=Leg(5.0, 0.0, 0.0),
            far_leg=Leg(5.0, 0.0, 0.0),
            near_arm=Arm(9.0 - 2.0 * t, 0.0),
            far_arm=Arm(7.0 + 1.5 * t, 0.0),
        ))
    return frames




def karen_run() -> list[Pose]:
    """Eight frames: four keys per step, alternating legs and a counter-swing."""
    keys = [
        Pose(hip_dx=-0.8, hip_dy=-3.0, torso=7.0, head=-3.0,
             near_leg=Leg(5.0, 0.0, 0.0), far_leg=Leg(15.0, 100.0, 0.0),
             near_arm=Arm(4.0, 0.0), far_arm=Arm(74.0, 0.0)),
        Pose(hip_dx=-0.4, hip_dy=0.6, torso=8.0, head=-3.5,
             near_leg=Leg(6.0, 8.0, 0.0), far_leg=Leg(12.0, 44.0, 0.0),
             near_arm=Arm(22.0, 0.0), far_arm=Arm(40.0, 0.0)),
        Pose(hip_dx=0.4, hip_dy=3.0, torso=9.0, head=-4.0,
             near_leg=Leg(5.0, 0.0, 0.0), far_leg=Leg(6.0, 0.0, 0.0),
             near_arm=Arm(30.0, 0.0), far_arm=Arm(14.0, 0.0)),
        Pose(hip_dx=0.8, hip_dy=0.2, torso=8.0, head=-3.5,
             near_leg=Leg(9.0, 26.0, 0.0), far_leg=Leg(5.0, 0.0, 0.0),
             near_arm=Arm(12.0, 0.0), far_arm=Arm(52.0, 0.0)),
    ]
    out = list(keys)
    for p in keys:
        m = mirror_pose(p)
        # Arms swap with the legs, so the mirrored half keeps the counter-swing.
        out.append(m)
    return out




def karen_jump() -> list[Pose]:
    crouch = Pose(hip_dy=6.5, torso=10.0, head=4.0,
                  near_leg=Leg(14.0, 12.0, 0.0), far_leg=Leg(14.0, 12.0, 0.0),
                  near_arm=Arm(-12.0, 0.0), far_arm=Arm(-12.0, 0.0))
    launch = Pose(hip_dy=-4.0, torso=2.0, head=-2.0,
                  near_leg=Leg(4.0, 0.0, 0.0), far_leg=Leg(4.0, 0.0, 0.0),
                  near_arm=Arm(74.0, 0.0), far_arm=Arm(74.0, 0.0))
    rise = Pose(hip_dy=-3.0, torso=4.0, head=-3.0,
                near_leg=Leg(9.0, 58.0, 0.0), far_leg=Leg(7.0, 46.0, 0.0),
                near_arm=Arm(52.0, 0.0), far_arm=Arm(56.0, 0.0))
    fall = Pose(hip_dy=-0.5, torso=2.0, head=-1.0,
                near_leg=Leg(7.0, 16.0, 0.0), far_leg=Leg(6.0, 10.0, 0.0),
                near_arm=Arm(20.0, 0.0), far_arm=Arm(22.0, 0.0))
    return [crouch, launch, rise, fall]




def karen_dash() -> list[Pose]:
    a = Pose(hip_dy=4.5, torso=18.0, head=6.0,
             near_leg=Leg(16.0, 10.0, 0.0), far_leg=Leg(10.0, 30.0, 0.0),
             near_arm=Arm(-16.0, 0.0), far_arm=Arm(30.0, 0.0))
    b = Pose(hip_dy=1.0, torso=24.0, head=9.0,
             near_leg=Leg(20.0, 4.0, 0.0), far_leg=Leg(8.0, 66.0, 0.0),
             near_arm=Arm(-24.0, 0.0), far_arm=Arm(46.0, 0.0))
    c = Pose(hip_dy=3.0, torso=20.0, head=7.0,
             near_leg=Leg(12.0, 26.0, 0.0), far_leg=Leg(14.0, 18.0, 0.0),
             near_arm=Arm(-10.0, 0.0), far_arm=Arm(24.0, 0.0))
    return [a, b, c, b]




DRONE_BUILD = Build(width=56, height=82, ground=64.0, cx=28.0,
                    ankle=0.0, shin=0.0, thigh=0.0, torso=20.0,
                    head_w=13.0, head_h=12.0, head_lift=11.0, neck=1.5,
                    leg_r=4.0, arm_r=3.6, arm_upper=7.0, arm_lower=6.0,
                    shoulder_r=10.0, hip_r=8.0)
DRONE_STYLE = Style(
    hair=METAL, skin=METAL, coat=((46, 50, 64, 255), (94, 102, 122, 255), (168, 178, 200, 255)),
    shirt=SHIRT, pants=METAL, boots=METAL, gloves=METAL,
    accent=MAGENTA, trim=YELLOW, rim=(255, 120, 180), visor=None,
    hair_style="helmet", body_extra=rig.drone_body, head_extra=rig.drone_head,
)

ZOMBIE_BUILD = Build(width=64, height=98, ground=94.0, cx=32.0,
                     ankle=4.0, shin=11.0, thigh=9.0, torso=22.0,
                     head_w=12.4, head_h=14.0, head_lift=11.6,
                     leg_r=5.2, arm_r=4.4, arm_upper=9.6, arm_lower=7.6,
                     shoulder_r=11.0, hip_r=9.2)
ZOMBIE_STYLE = Style(
    hair=((36, 62, 40, 255), (68, 120, 60, 255), (118, 176, 96, 255)),
    skin=((84, 118, 74, 255), (128, 168, 108, 255), (176, 212, 148, 255)),
    coat=((40, 44, 38, 255), (74, 80, 66, 255), (112, 120, 98, 255)),
    shirt=((30, 32, 28, 255), (54, 58, 50, 255), (82, 88, 74, 255)),
    pants=((28, 30, 30, 255), (54, 58, 58, 255), (84, 90, 88, 255)),
    boots=BOOT, gloves=((32, 36, 30, 255), (58, 64, 52, 255), (92, 100, 82, 255)),
    accent=TOXIC, trim=YELLOW, rim=(140, 240, 120), visor=None,
    hair_style="spiky", body_extra=rig.zombie_body,
)

GHOST_BUILD = Build(width=64, height=96, ground=90.0, cx=32.0,
                    ankle=0.0, shin=8.0, thigh=8.0, torso=22.0,
                    head_w=12.6, head_h=14.4, head_lift=11.8,
                    leg_r=5.0, arm_r=4.0, arm_upper=9.0, arm_lower=7.2,
                    shoulder_r=10.6, hip_r=8.8)
GHOST_STYLE = Style(
    hair=VIOLET, skin=((84, 58, 128, 255), (132, 96, 184, 255), (186, 152, 228, 255)),
    coat=((62, 30, 104, 255), (110, 62, 168, 255), (166, 118, 216, 255)),
    shirt=VIOLET, pants=VIOLET, boots=VIOLET,
    gloves=((56, 30, 96, 255), (104, 60, 160, 255), (160, 116, 212, 255)),
    accent=CYAN, trim=(150, 240, 255, 255), rim=(190, 160, 255), visor=None,
    hair_style="hood", body_extra=rig.ghost_body,
)

SHOOTER_BUILD = Build(width=64, height=98, ground=94.0, cx=32.0,
                      ankle=4.0, shin=11.0, thigh=9.0, torso=22.0,
                      head_w=12.6, head_h=13.6, head_lift=11.8,
                      leg_r=5.4, arm_r=4.6, arm_upper=9.8, arm_lower=7.8,
                      shoulder_r=12.0, hip_r=9.4)
SHOOTER_STYLE = Style(
    hair=METAL, skin=((120, 96, 84, 255), (176, 140, 120, 255), (216, 186, 164, 255)),
    coat=((58, 34, 30, 255), (128, 62, 44, 255), (186, 108, 72, 255)),
    shirt=((34, 30, 28, 255), (62, 56, 50, 255), (94, 86, 76, 255)),
    pants=((28, 26, 26, 255), (56, 52, 50, 255), (88, 82, 78, 255)),
    boots=BOOT, gloves=GLOVE, accent=ORANGE, trim=YELLOW,
    rim=(255, 160, 90), visor=None, hair_style="helmet",
)

HUNTER_BUILD = Build(width=108, height=140, ground=134.0, cx=54.0,
                     ankle=5.0, shin=16.0, thigh=14.0, torso=30.0,
                     head_w=13.0, head_h=13.0, head_lift=12.0,
                     leg_r=7.4, arm_r=6.2, arm_upper=13.0, arm_lower=10.0,
                     shoulder_r=15.0, hip_r=12.6)
HUNTER_STYLE = Style(
    hair=METAL, skin=METAL,
    coat=((44, 46, 60, 255), (94, 98, 118, 255), (156, 162, 184, 255)),
    shirt=((30, 30, 42, 255), (58, 58, 76, 255), (92, 92, 116, 255)),
    pants=((36, 36, 48, 255), (72, 74, 92, 255), (112, 116, 138, 255)),
    boots=((24, 24, 34, 255), (48, 50, 66, 255), (86, 90, 110, 255)),
    gloves=METAL, accent=MAGENTA, trim=YELLOW,
    rim=(255, 90, 190), visor=None, hair_style="helmet", body_extra=rig.hunter_body,
)

BLADE_BUILD = Build(width=72, height=100, ground=96.0, cx=36.0,
                    ankle=4.0, shin=12.0, thigh=10.0, torso=23.0,
                    head_w=12.6, head_h=14.0, head_lift=11.8,
                    leg_r=5.2, arm_r=4.2, arm_upper=10.0, arm_lower=8.0,
                    shoulder_r=11.0, hip_r=9.0)
BLADE_STYLE = Style(
    hair=((24, 30, 44, 255), (44, 56, 80, 255), (78, 100, 132, 255)),
    skin=((132, 104, 92, 255), (188, 152, 132, 255), (226, 196, 176, 255)),
    coat=((26, 30, 44, 255), (52, 62, 88, 255), (92, 108, 148, 255)),
    shirt=((18, 20, 30, 255), (36, 42, 58, 255), (62, 72, 96, 255)),
    pants=((22, 24, 34, 255), (44, 48, 66, 255), (74, 82, 108, 255)),
    boots=BOOT, gloves=((20, 22, 32, 255), (42, 46, 62, 255), (74, 82, 104, 255)),
    accent=MAGENTA, trim=CYAN, rim=(120, 220, 255), visor=LENS,
    hair_style="spiky", body_extra=rig.blade_body,
)

BOSS_BUILD = Build(width=200, height=204, ground=188.0, cx=100.0,
                   ankle=8.0, shin=26.0, thigh=22.0, torso=46.0,
                   head_w=19.0, head_h=19.0, head_lift=17.0,
                   leg_r=11.0, arm_r=9.0, arm_upper=20.0, arm_lower=16.0,
                   shoulder_r=24.0, hip_r=20.0)
BOSS_STYLE = Style(
    hair=((52, 20, 40, 255), (126, 40, 78, 255), (198, 80, 122, 255)),
    skin=METAL,
    coat=((38, 34, 58, 255), (78, 70, 112, 255), (132, 122, 176, 255)),
    shirt=((26, 22, 40, 255), (52, 46, 78, 255), (88, 80, 120, 255)),
    pants=((30, 28, 46, 255), (62, 58, 90, 255), (100, 96, 136, 255)),
    boots=((22, 20, 34, 255), (46, 44, 68, 255), (80, 76, 112, 255)),
    gloves=METAL, accent=MAGENTA, trim=YELLOW,
    rim=(255, 80, 180), visor=None, hair_style="helmet", body_extra=rig.boss_body,
)


def drone_hover() -> list[Pose]:
    out = []
    for i in range(6):
        t = i / 6.0 * math_tau()
        out.append(Pose(
            hip_dy=-2.6 + math.sin(t) * 2.4,
            torso=-4.0 + math.sin(t + 0.6) * 2.0,
            head=2.0 + math.sin(t * 1.4) * 3.0,
            near_leg=Leg(0, 0, 0), far_leg=Leg(0, 0, 0),
            near_arm=Arm(-16 + math.sin(t) * 6, 24),
            far_arm=Arm(-16 + math.sin(t + 0.8) * 6, 24),
            extra={"glow": (math.sin(t) + 1.0) * 0.5},
        ))
    return out


def math_tau():
    import math
    return math.tau


def zombie_shamble() -> list[Pose]:
    out = []
    for i in range(6):
        t = i / 6.0 * math_tau()
        swing = 16.0 * math.sin(t)
        out.append(Pose(
            hip_dy=1.2 + math.sin(t * 2.0) * 1.4,
            hip_dx=math.sin(t) * 1.2,
            torso=13.0 + math.sin(t) * 2.0,
            head=-9.0 - math.sin(t) * 4.0,
            near_leg=Leg(-swing * 0.6, 12.0 + abs(swing) * 0.4, 6.0),
            far_leg=Leg(swing * 0.6, 10.0 + abs(swing) * 0.4, 6.0),
            near_arm=Arm(24.0 + math.sin(t) * 8.0, 46.0),
            far_arm=Arm(22.0 + math.sin(t + 0.7) * 8.0, 44.0),
        ))
    return out


def ghost_float() -> list[Pose]:
    out = []
    for i in range(6):
        t = i / 6.0 * math_tau()
        out.append(Pose(
            hip_dy=-4.0 + math.sin(t) * 3.0,
            torso=2.0 + math.sin(t + 0.4) * 3.0,
            head=1.0 - math.sin(t) * 4.0,
            near_leg=Leg(-6.0 + math.sin(t) * 5.0, 18.0 + math.sin(t) * 8.0, 0.0),
            far_leg=Leg(4.0 - math.sin(t) * 5.0, 16.0 - math.sin(t) * 8.0, 0.0),
            near_arm=Arm(12.0 + math.sin(t + 1.0) * 10.0, 34.0),
            far_arm=Arm(10.0 + math.sin(t - 0.6) * 10.0, 32.0),
            alpha=218 if i % 2 else 236,
            extra={"orbit": t},
        ))
    return out


def shooter_idle() -> list[Pose]:
    out = []
    for i in range(4):
        t = i / 4.0 * math_tau()
        out.append(Pose(
            hip_dy=0.6 + math.sin(t) * 0.8,
            torso=5.0 + math.sin(t) * 1.2,
            head=-4.0,
            near_leg=Leg(-8.0, 12.0, 4.0), far_leg=Leg(10.0, 10.0, 2.0),
            near_arm=Arm(-30.0, -62.0), far_arm=Arm(28.0, -70.0),
        ))
    return out


def shooter_fire() -> list[Pose]:
    base = shooter_idle()[0]
    kick = Pose(hip_dy=1.6, torso=1.0, head=-2.0,
                near_leg=Leg(-8.0, 14.0, 4.0), far_leg=Leg(10.0, 12.0, 2.0),
                near_arm=Arm(-38.0, -58.0), far_arm=Arm(24.0, -66.0))
    return [kick, lerp_pose(kick, base, 0.55)]


def hunter_walk() -> list[Pose]:
    out = []
    for i in range(6):
        t = i / 6.0 * math_tau()
        swing = 14.0 * math.sin(t)
        out.append(Pose(
            hip_dy=1.0 + math.sin(t * 2.0) * 1.8,
            torso=6.0 + math.sin(t) * 1.5,
            head=-4.0,
            near_leg=Leg(-swing, 16.0 + abs(swing) * 0.5, 6.0),
            far_leg=Leg(swing, 14.0 + abs(swing) * 0.5, 6.0),
            near_arm=Arm(-swing * 0.8, -30.0), far_arm=Arm(swing * 0.8, -34.0),
        ))
    return out


def blade_run() -> list[Pose]:
    out = []
    for i in range(6):
        t = i / 6.0 * math_tau()
        swing = 26.0 * math.sin(t)
        out.append(Pose(
            hip_dy=-1.0 + math.sin(t * 2.0) * 2.4,
            torso=17.0 + math.sin(t) * 3.0,
            head=-13.0,
            near_leg=Leg(-swing, 34.0 + abs(swing) * 0.6, 12.0),
            far_leg=Leg(swing, 30.0 + abs(swing) * 0.6, 12.0),
            near_arm=Arm(-40.0 + swing * 0.5, -50.0),
            far_arm=Arm(30.0 - swing * 0.5, -60.0),
            extra={"scarf": t * 2.0},
        ))
    return out


def boss_idle() -> list[Pose]:
    out = []
    for i in range(6):
        t = i / 6.0 * math_tau()
        out.append(Pose(
            hip_dy=1.0 + math.sin(t * 2.0) * 1.6,
            torso=4.0 + math.sin(t) * 2.0,
            head=-2.0 + math.sin(t + 1.0) * 2.0,
            near_leg=Leg(-4.0, 10.0, 4.0), far_leg=Leg(6.0, 8.0, 2.0),
            near_arm=Arm(-18.0 + math.sin(t) * 6.0, -26.0),
            far_arm=Arm(16.0 + math.sin(t + 0.9) * 6.0, -22.0),
            extra={"core": (math.sin(t * 2.0) + 1.0) * 0.5},
        ))
    return out


def boss_slam() -> list[Pose]:
    wind = Pose(hip_dy=3.0, torso=-6.0, head=6.0,
                near_leg=Leg(-6.0, 16.0, 6.0), far_leg=Leg(8.0, 14.0, 4.0),
                near_arm=Arm(-64.0, -30.0), far_arm=Arm(20.0, -20.0),
                extra={"core": 0.2})
    slam = Pose(hip_dy=7.0, torso=22.0, head=-16.0,
                near_leg=Leg(-16.0, 30.0, 10.0), far_leg=Leg(18.0, 26.0, 8.0),
                near_arm=Arm(46.0, -8.0), far_arm=Arm(-10.0, -18.0),
                extra={"core": 1.0})
    return [wind, slam, lerp_pose(wind, slam, 0.4)]


TRACKS = {
    "karen": (KAREN_BUILD, KAREN_STYLE, {
        "idle": karen_idle(), "run": karen_run(), "jump": karen_jump(), "dash": karen_dash(),
    }),
    "drone": (DRONE_BUILD, DRONE_STYLE, {"idle": drone_hover()}),
    "zombie": (ZOMBIE_BUILD, ZOMBIE_STYLE, {"idle": zombie_shamble()}),
    "ghost": (GHOST_BUILD, GHOST_STYLE, {"idle": ghost_float()}),
    "shooter": (SHOOTER_BUILD, SHOOTER_STYLE, {"idle": shooter_idle(), "fire": shooter_fire()}),
    "hunter": (HUNTER_BUILD, HUNTER_STYLE, {"idle": hunter_walk()}),
    "blade": (BLADE_BUILD, BLADE_STYLE, {"idle": blade_run()}),
    "boss": (BOSS_BUILD, BOSS_STYLE, {"idle": boss_idle(), "slam": boss_slam()}),
}


FPS = {"idle": 7.0, "run": 16.0, "jump": 12.0, "dash": 22.0, "fire": 16.0, "slam": 9.0}


def main(argv: list[str]):
    only = set(argv[1:])
    OUT.mkdir(parents=True, exist_ok=True)
    PREVIEW.mkdir(parents=True, exist_ok=True)
    entries = []
    for name, (build, style, tracks) in TRACKS.items():
        if only and name not in only:
            continue
        frames: list[Image.Image] = []
        meta = []
        for track, poses in tracks.items():
            group = [compose(build, style, pose, weapon=None)
                     for pose in poses]
            meta.append((track, len(frames), len(group), FPS.get(track, 8.0)))
            frames.extend(group)
        rig.strip(frames, OUT / f"actor_{name}.png")
        entries.append((name, build, meta))
        print(name, len(frames), frames[0].size, meta)

    lines = [
        "// Generated by scripts/gen_actors.py. Do not edit by hand.",
        "",
        "#[derive(Clone, Copy)]",
        "pub struct Track {",
        "    pub name: &'static str,",
        "    pub start: u16,",
        "    pub count: u16,",
        "    pub fps: f32,",
        "}",
        "",
        "#[derive(Clone, Copy)]",
        "pub struct Sheet {",
        "    pub key: &'static str,",
        "    pub frame_w: f32,",
        "    pub frame_h: f32,",
        "    pub anchor_y: f32,",
        "    pub tracks: &'static [Track],",
        "}",
        "",
        "impl Sheet {",
        "    pub fn track(&self, name: &str) -> Track {",
        "        self.tracks.iter().copied().find(|t| t.name == name).unwrap_or(self.tracks[0])",
        "    }",
        "}",
        "",
    ]
    for name, build, meta in entries:
        const = name.upper()
        lines.append(f"pub static {const}: Sheet = Sheet {{")
        lines.append(f'    key: "{name}",')
        lines.append(f"    frame_w: {build.width}.0,")
        lines.append(f"    frame_h: {build.height}.0,")
        lines.append(f"    anchor_y: {build.ground},")
        lines.append("    tracks: &[")
        for track, start, count, fps in meta:
            lines.append(f'        Track {{ name: "{track}", start: {start}, count: {count}, fps: {fps} }},')
        lines.append("    ],")
        lines.append("};")
        lines.append("")
    (Path(__file__).parent.parent / "src" / "actor_frames.rs").write_text("\n".join(lines), encoding="utf-8")
    print("wrote actor_frames.rs")


if __name__ == "__main__":
    main(sys.argv)
