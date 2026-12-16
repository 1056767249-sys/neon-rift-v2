//! Sprite sheets and frame playback.
//!
//! Every actor is one horizontal sheet produced by `scripts/gen_actors.py`, plus
//! a generated table describing where each animation track starts. Drawing picks
//! the frame from the track's fps and the actor's own animation clock, so the
//! cast animates from real per-frame art instead of slid slices.

use crate::actor_frames::{
    Sheet, Track, ACTOR_SCALE, CLEANER, CLOUD, DRONE, ENEMY_COUNT, HERO, HERO_COUNT, MAW, MAGE,
    ORB,
};
use crate::boss_frames::BOSS_COUNT;
use crate::vendor_frames::{VENDOR_COUNT, VENDORS};
use crate::game::{
    BossKind, Drop, DropKind, EliteAffix, Enemy, EnemyKind, Pickup, Player, WeaponKind,
    BOSS_BREAK_TIME, BOSS_DEATH_TIME, BOSS_POSE_TIME, PICKUP_FADE, THEME_COUNT,
};
use crate::loadout::Rarity;
use raylib_sys::{
    Color,
    ImageFormat,
    LoadImageFromMemory,
    LoadTextureFromImage,
    PixelFormat,
    Rectangle,
    SetTextureFilter,
    Texture2D,
    TextureFilter,
    UnloadImage,
    UnloadTexture,
    Vector2,
};
use crate::paint::{
    circle as DrawCircle,
    circle_lines as DrawCircleLines,
    ellipse as DrawEllipse,
    ellipse_lines as DrawEllipseLines,
    line_ex as DrawLineEx,
    poly as DrawPoly,
    rectangle as DrawRectangle,
    rectangle_lines as DrawRectangleLines,
    ring as DrawRing,
    texture_pro as DrawTexturePro,
};
use raylib_sys::{rlDrawRenderBatchActive, rlSetTexture};
use std::cell::Cell;
use std::ffi::{c_float, c_int, CString};

static HERO_PNGS: [&[u8]; HERO_COUNT] = [
    include_bytes!("../assets/sprites/hero_ch1.png"),
    include_bytes!("../assets/sprites/hero_ch2.png"),
    include_bytes!("../assets/sprites/hero_ch3.png"),
    include_bytes!("../assets/sprites/hero_ch4.png"),
    include_bytes!("../assets/sprites/hero_ch5.png"),
    include_bytes!("../assets/sprites/hero_ch6.png"),
    include_bytes!("../assets/sprites/hero_ch7.png"),
];
/// One sheet per (theme, monster).  The six bodies cover the six behaviour
/// slots; the eight rows are the paint jobs of the eight painted rooms, so a
/// room always fields machines from its own production line.
static ENEMY_PNGS: [[&[u8]; ENEMY_COUNT]; THEME_COUNT] = [
    [
        include_bytes!("../assets/sprites/enemy_drone_t0.png"),
        include_bytes!("../assets/sprites/enemy_cleaner_t0.png"),
        include_bytes!("../assets/sprites/enemy_orb_t0.png"),
        include_bytes!("../assets/sprites/enemy_mage_t0.png"),
        include_bytes!("../assets/sprites/enemy_cloud_t0.png"),
        include_bytes!("../assets/sprites/enemy_maw_t0.png"),
    ],
    [
        include_bytes!("../assets/sprites/enemy_drone_t1.png"),
        include_bytes!("../assets/sprites/enemy_cleaner_t1.png"),
        include_bytes!("../assets/sprites/enemy_orb_t1.png"),
        include_bytes!("../assets/sprites/enemy_mage_t1.png"),
        include_bytes!("../assets/sprites/enemy_cloud_t1.png"),
        include_bytes!("../assets/sprites/enemy_maw_t1.png"),
    ],
    [
        include_bytes!("../assets/sprites/enemy_drone_t2.png"),
        include_bytes!("../assets/sprites/enemy_cleaner_t2.png"),
        include_bytes!("../assets/sprites/enemy_orb_t2.png"),
        include_bytes!("../assets/sprites/enemy_mage_t2.png"),
        include_bytes!("../assets/sprites/enemy_cloud_t2.png"),
        include_bytes!("../assets/sprites/enemy_maw_t2.png"),
    ],
    [
        include_bytes!("../assets/sprites/enemy_drone_t3.png"),
        include_bytes!("../assets/sprites/enemy_cleaner_t3.png"),
        include_bytes!("../assets/sprites/enemy_orb_t3.png"),
        include_bytes!("../assets/sprites/enemy_mage_t3.png"),
        include_bytes!("../assets/sprites/enemy_cloud_t3.png"),
        include_bytes!("../assets/sprites/enemy_maw_t3.png"),
    ],
    [
        include_bytes!("../assets/sprites/enemy_drone_t4.png"),
        include_bytes!("../assets/sprites/enemy_cleaner_t4.png"),
        include_bytes!("../assets/sprites/enemy_orb_t4.png"),
        include_bytes!("../assets/sprites/enemy_mage_t4.png"),
        include_bytes!("../assets/sprites/enemy_cloud_t4.png"),
        include_bytes!("../assets/sprites/enemy_maw_t4.png"),
    ],
    [
        include_bytes!("../assets/sprites/enemy_drone_t5.png"),
        include_bytes!("../assets/sprites/enemy_cleaner_t5.png"),
        include_bytes!("../assets/sprites/enemy_orb_t5.png"),
        include_bytes!("../assets/sprites/enemy_mage_t5.png"),
        include_bytes!("../assets/sprites/enemy_cloud_t5.png"),
        include_bytes!("../assets/sprites/enemy_maw_t5.png"),
    ],
    [
        include_bytes!("../assets/sprites/enemy_drone_t6.png"),
        include_bytes!("../assets/sprites/enemy_cleaner_t6.png"),
        include_bytes!("../assets/sprites/enemy_orb_t6.png"),
        include_bytes!("../assets/sprites/enemy_mage_t6.png"),
        include_bytes!("../assets/sprites/enemy_cloud_t6.png"),
        include_bytes!("../assets/sprites/enemy_maw_t6.png"),
    ],
    [
        include_bytes!("../assets/sprites/enemy_drone_t7.png"),
        include_bytes!("../assets/sprites/enemy_cleaner_t7.png"),
        include_bytes!("../assets/sprites/enemy_orb_t7.png"),
        include_bytes!("../assets/sprites/enemy_mage_t7.png"),
        include_bytes!("../assets/sprites/enemy_cloud_t7.png"),
        include_bytes!("../assets/sprites/enemy_maw_t7.png"),
    ],
];
/// Pickup icons, one per weapon, in `WeaponKind::ALL` order.
static ITEM_PNGS: [&[u8]; 10] = [
    include_bytes!("../assets/sprites/item_wp01.png"),
    include_bytes!("../assets/sprites/item_wp02.png"),
    include_bytes!("../assets/sprites/item_wp03.png"),
    include_bytes!("../assets/sprites/item_wp04.png"),
    include_bytes!("../assets/sprites/item_wp05.png"),
    include_bytes!("../assets/sprites/item_wp06.png"),
    include_bytes!("../assets/sprites/item_wp07.png"),
    include_bytes!("../assets/sprites/item_wp08.png"),
    include_bytes!("../assets/sprites/item_wp09.png"),
    include_bytes!("../assets/sprites/item_wp10.png"),
];

/// One sheet per shelter vendor, in `HUB_STATIONS` order.
static VENDOR_PNGS: [&[u8]; VENDOR_COUNT] = [
    include_bytes!("../assets/sprites/npc_guide.png"),
    include_bytes!("../assets/sprites/npc_archivist.png"),
    include_bytes!("../assets/sprites/npc_keeper.png"),
    include_bytes!("../assets/sprites/npc_merchant.png"),
    include_bytes!("../assets/sprites/npc_scribe.png"),
    include_bytes!("../assets/sprites/npc_tinker.png"),
];

/// Loot icons, in `DropKind::ALL` order.  Deliberately 80% of the weapon
/// icons so the floor reads as guns first, clutter second.
static DROP_PNGS: [&[u8]; 7] = [
    include_bytes!("../assets/sprites/item_drop01.png"),
    include_bytes!("../assets/sprites/item_drop02.png"),
    include_bytes!("../assets/sprites/item_drop03.png"),
    include_bytes!("../assets/sprites/item_drop04.png"),
    include_bytes!("../assets/sprites/item_drop05.png"),
    include_bytes!("../assets/sprites/item_drop06.png"),
    include_bytes!("../assets/sprites/item_drop07.png"),
];

/// One 22 px companion per `PetKind`, in `PetKind::ALL` order.
static PET_PNGS: [&[u8]; 6] = [
    include_bytes!("../assets/sprites/pet_homing.png"),
    include_bytes!("../assets/sprites/pet_bulwark.png"),
    include_bytes!("../assets/sprites/pet_magnet.png"),
    include_bytes!("../assets/sprites/pet_leech.png"),
    include_bytes!("../assets/sprites/pet_spark.png"),
    include_bytes!("../assets/sprites/pet_sentry.png"),
];

/// One sheet per boss, in `BossKind::ALL` order.  These are never uploaded as
/// they are: each is decoded and repainted into the run's palette on demand.
static BOSS_PNGS: [&[u8]; BOSS_COUNT] = [
    include_bytes!("../assets/sprites/boss_bell.png"),
    include_bytes!("../assets/sprites/boss_monitor.png"),
    include_bytes!("../assets/sprites/boss_wraith.png"),
    include_bytes!("../assets/sprites/boss_crown.png"),
    include_bytes!("../assets/sprites/boss_veil.png"),
    include_bytes!("../assets/sprites/boss_rail.png"),
    include_bytes!("../assets/sprites/boss_hive.png"),
    include_bytes!("../assets/sprites/boss_stitch.png"),
];

const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};

/// One palette per boss variant: `(hue degrees, saturation, gain)`.
///
/// 233 variants come from a golden-angle hue step (every extra variant lands in
/// the widest remaining gap), with saturation and gain stepped on co-prime
/// cycles so neighbouring indices never clash.  Variant 0 is the untouched
/// sheet, kept as a reference for the art.
pub fn boss_palette(variant: u32) -> (f32, f32, f32) {
    if variant == 0 {
        return (0.0, 1.0, 1.0);
    }
    let hue = (variant as f32 * 137.508) % 360.0;
    let sat = 0.82 + (variant % 7) as f32 * 0.06;
    let gain = 0.90 + (variant % 5) as f32 * 0.05;
    (hue, sat, gain)
}

/// Fully saturated RGB for a hue, used to wash colour into grey pixels.
fn hue_rgb(hue: f32) -> (f32, f32, f32) {
    let h = (hue.rem_euclid(360.0)) / 60.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    match h as i32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    }
}

/// The flat colour a boss variant wears, for markers drawn before the fight.
/// The route board can then promise the palette as well as the name: the chip
/// on the card is the colour that walks out of the last door.
pub fn boss_accent(variant: u32) -> (u8, u8, u8) {
    let (hue, sat, gain) = boss_palette(variant);
    let (r, g, b) = hue_rgb(hue);
    let wash = |c: f32| {
        // Lift the darkest channel so the chip reads on a near-black panel,
        // then let saturation and gain pull it back toward the body it marks.
        ((0.42 + 0.58 * c) * sat * gain * 255.0).clamp(0.0, 255.0) as u8
    };
    (wash(r), wash(g), wash(b))
}

/// Decode a boss sheet, repaint it in `variant`'s palette, upload it.
///
/// The tint is a real repaint, not a `colDiffuse` multiply: a multiply can only
/// darken, which turns every boss into mud.  Two passes do the work:
///
/// * a luminance-preserving hue rotation, which moves the *coloured* part of
///   the sheet without touching its shading;
/// * a hue wash weighted by how grey a pixel is, because two of the five sheets
///   (the wraith and the veil) are nearly monochrome and cannot be rotated into
///   a new colour at all.
unsafe fn recolour_boss(bytes: &[u8], variant: u32) -> Texture2D {
    let ext = CString::new(".png").unwrap();
    let mut image = LoadImageFromMemory(ext.as_ptr(), bytes.as_ptr(), bytes.len() as c_int);
    ImageFormat(
        &mut image,
        PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as c_int,
    );
    let (hue, sat, gain) = boss_palette(variant);
    if variant != 0 && !image.data.is_null() {
        let count = (image.width * image.height) as usize;
        let pixels = std::slice::from_raw_parts_mut(image.data as *mut u8, count * 4);
        let angle = hue.to_radians();
        let (sin, cos) = angle.sin_cos();
        // Standard luminance-preserving hue rotation matrix.
        let m = [
            0.299 + 0.701 * cos + 0.168 * sin,
            0.587 - 0.587 * cos + 0.330 * sin,
            0.114 - 0.114 * cos - 0.497 * sin,
            0.299 - 0.299 * cos - 0.328 * sin,
            0.587 + 0.413 * cos + 0.035 * sin,
            0.114 - 0.114 * cos + 0.292 * sin,
            0.299 - 0.300 * cos + 1.250 * sin,
            0.587 - 0.588 * cos - 1.050 * sin,
            0.114 + 0.886 * cos - 0.203 * sin,
        ];
        let (hr, hg, hb) = hue_rgb(hue);
        for px in pixels.chunks_exact_mut(4) {
            if px[3] == 0 {
                continue;
            }
            let (r, g, b) = (px[0] as f32, px[1] as f32, px[2] as f32);
            let nr = m[0] * r + m[1] * g + m[2] * b;
            let ng = m[3] * r + m[4] * g + m[5] * b;
            let nb = m[6] * r + m[7] * g + m[8] * b;
            let lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
            // How much colour the pixel actually carries.  A boss is painted
            // in a steel ramp plus one saturated neon, so this separates the
            // two: the neon rotates to the variant hue, the steel stays steel.
            // Rotating everything (the old behaviour) flattened a painted body
            // into a single flat hue the moment a variant was rolled.
            let spread = (r.max(g).max(b) - r.min(g).min(b)) / r.max(g).max(b).max(1.0);
            let rot_w = spread.powf(1.5);
            // The shadow side takes a little of the variant colour even where
            // it is grey, so the mood still changes with the palette.
            let tint = 0.22 * (1.0 - spread);
            let h = (hr * 255.0 * lum, hg * 255.0 * lum, hb * 255.0 * lum);
            let paint = |rotated: f32, base: f32, target: f32| {
                let mixed = rotated * rot_w + base * (1.0 - rot_w);
                let mixed = mixed * (1.0 - tint) + target * tint;
                let l = 0.299 * nr * rot_w + 0.587 * ng * rot_w + 0.114 * nb * rot_w
                    + (0.299 * r + 0.587 * g + 0.114 * b) * (1.0 - rot_w);
                ((l + (mixed - l) * sat) * gain).clamp(0.0, 255.0) as u8
            };
            px[0] = paint(nr, r, h.0);
            px[1] = paint(ng, g, h.1);
            px[2] = paint(nb, b, h.2);
        }
    }
    let texture = LoadTextureFromImage(image);
    UnloadImage(image);
    SetTextureFilter(texture, TextureFilter::TEXTURE_FILTER_POINT as i32);
    texture
}

/// Holds at most one repainted boss at a time.  A run only ever shows one boss,
/// so keeping five six-megabyte sheets resident would be waste; switching boss
/// costs one decode at the node transition.
struct BossArt {
    cache: Cell<Option<(u8, u32, Texture2D)>>,
}

impl BossArt {
    fn new() -> Self {
        Self {
            cache: Cell::new(None),
        }
    }

    unsafe fn texture(&self, kind: BossKind, variant: u32) -> Texture2D {
        let index = kind.index() as u8;
        if let Some((cached, cached_variant, texture)) = self.cache.get() {
            if cached == index && cached_variant == variant {
                return texture;
            }
            // Flush queued geometry before releasing the sheet.  rlgl batches
            // by GL texture id, and the driver is free to hand the same id to
            // the next texture — without a flush, already-queued vertices would
            // sample the *new* sheet and every boss in a frame would come out
            // in the last palette drawn.
            rlDrawRenderBatchActive();
            rlSetTexture(0);
            UnloadTexture(texture);
            self.cache.set(None);
        }
        let texture = recolour_boss(BOSS_PNGS[index as usize], variant);
        self.cache.set(Some((index, variant, texture)));
        texture
    }

    unsafe fn unload(&self) {
        if let Some((_, _, texture)) = self.cache.take() {
            UnloadTexture(texture);
        }
    }
}

pub struct SpriteBank {
    pub player: [Texture2D; HERO_COUNT],
    pub vendors: [Texture2D; VENDOR_COUNT],
    enemies: [[Texture2D; ENEMY_COUNT]; THEME_COUNT],
    items: [Texture2D; 10],
    drops: [Texture2D; 7],
    pets: [Texture2D; 6],
    boss: BossArt,
}

impl SpriteBank {
    pub unsafe fn load() -> Self {
        Self {
            player: [
                load_png(HERO_PNGS[0]),
                load_png(HERO_PNGS[1]),
                load_png(HERO_PNGS[2]),
                load_png(HERO_PNGS[3]),
                load_png(HERO_PNGS[4]),
                load_png(HERO_PNGS[5]),
                load_png(HERO_PNGS[6]),
            ],
            vendors: [
                load_png(VENDOR_PNGS[0]),
                load_png(VENDOR_PNGS[1]),
                load_png(VENDOR_PNGS[2]),
                load_png(VENDOR_PNGS[3]),
                load_png(VENDOR_PNGS[4]),
                load_png(VENDOR_PNGS[5]),
            ],
            enemies: {
                let mut bank: [[Texture2D; ENEMY_COUNT]; THEME_COUNT] =
                    std::mem::zeroed();
                for theme in 0..THEME_COUNT {
                    for kind in 0..ENEMY_COUNT {
                        bank[theme][kind] = load_png(ENEMY_PNGS[theme][kind]);
                    }
                }
                bank
            },
            items: [
                load_png(ITEM_PNGS[0]),
                load_png(ITEM_PNGS[1]),
                load_png(ITEM_PNGS[2]),
                load_png(ITEM_PNGS[3]),
                load_png(ITEM_PNGS[4]),
                load_png(ITEM_PNGS[5]),
                load_png(ITEM_PNGS[6]),
                load_png(ITEM_PNGS[7]),
                load_png(ITEM_PNGS[8]),
                load_png(ITEM_PNGS[9]),
            ],
            drops: [
                load_png(DROP_PNGS[0]),
                load_png(DROP_PNGS[1]),
                load_png(DROP_PNGS[2]),
                load_png(DROP_PNGS[3]),
                load_png(DROP_PNGS[4]),
                load_png(DROP_PNGS[5]),
                load_png(DROP_PNGS[6]),
            ],
            pets: [
                load_png(PET_PNGS[0]),
                load_png(PET_PNGS[1]),
                load_png(PET_PNGS[2]),
                load_png(PET_PNGS[3]),
                load_png(PET_PNGS[4]),
                load_png(PET_PNGS[5]),
            ],
            boss: BossArt::new(),
        }
    }

    pub unsafe fn unload(&self) {
        for texture in self
            .player
            .iter()
            .copied()
            .chain(self.vendors.iter().copied())
            .chain(self.enemies.iter().flatten().copied())
            .chain(self.items.iter().copied())
            .chain(self.drops.iter().copied())
            .chain(self.pets.iter().copied())
        {
            UnloadTexture(texture);
        }
        self.boss.unload();
    }

    fn enemy_art(&self, kind: EnemyKind, theme: usize) -> (Texture2D, &'static Sheet) {
        const SHEETS: [&Sheet; ENEMY_COUNT] = [&DRONE, &CLEANER, &ORB, &MAGE, &CLOUD, &MAW];
        let index = kind.index().min(ENEMY_COUNT - 1);
        let theme = theme.min(THEME_COUNT - 1);
        (self.enemies[theme][index], SHEETS[index])
    }

    /// Repainted boss sheet for this run's palette.
    pub unsafe fn boss_texture(&self, kind: BossKind, variant: u32) -> Texture2D {
        self.boss.texture(kind, variant)
    }

    /// Texture of the weapon's floor pickup icon.
    pub fn weapon_texture(&self, weapon: WeaponKind) -> Texture2D {
        self.items[weapon.icon() as usize % self.items.len()]
    }

    /// Texture of a loot icon.
    pub fn drop_texture(&self, kind: DropKind) -> Texture2D {
        self.drops[kind.index().min(self.drops.len() - 1)]
    }

    /// Texture of a combat companion.
    pub fn pet_texture(&self, kind: crate::pets::PetKind) -> Texture2D {
        self.pets[kind.index().min(self.pets.len() - 1)]
    }
}

/// Draw a companion: its sprite, a coloured ground glint and, once evolved,
/// a low orbit ring so Lv3 reads at a glance without a HUD tooltip.
pub unsafe fn draw_pet(bank: &SpriteBank, pet: &crate::pets::Pet, r: crate::game::Rect) {
    let texture = bank.pet_texture(pet.kind);
    let (cr, cg, cb) = pet.kind.color();
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    let scale = if pet.evolved() { 1.25 } else { 1.0 };
    let w = texture.width as f32 * scale;
    let h = texture.height as f32 * scale;
    // A level shows as pips under the feet, one cell per level.
    for i in 0..pet.level {
        DrawRectangle(
            (cx - (pet.level as f32 - 1.0) * 3.0 + i as f32 * 6.0 - 1.0) as c_int,
            (r.y + r.h - 1.0) as c_int,
            3,
            2,
            Color {
                r: cr,
                g: cg,
                b: cb,
                a: 230,
            },
        );
    }
    DrawTexturePro(
        texture,
        Rectangle {
            x: 0.0,
            y: 0.0,
            width: texture.width as f32,
            height: texture.height as f32,
        },
        Rectangle {
            x: cx - w * 0.5,
            y: cy - h * 0.5,
            width: w,
            height: h,
        },
        Vector2 { x: 0.0, y: 0.0 },
        0.0,
        WHITE,
    );
    if pet.evolved() {
        DrawRing(
            Vector2 { x: cx, y: cy },
            w * 0.62,
            w * 0.68,
            0.0,
            360.0,
            32,
            Color {
                r: cr,
                g: cg,
                b: cb,
                a: 150,
            },
        );
    }
}

/// Draw an unhatched egg: the drop icon, a soft glow and a small crack pulse.
pub unsafe fn draw_egg(bank: &SpriteBank, egg: &crate::pets::Egg, r: crate::game::Rect) {
    let texture = bank.drop_texture(DropKind::Egg);
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    let bob = (egg.phase * 1.4).sin() * 1.5;
    DrawCircle(
        cx as c_int,
        (cy + bob) as c_int,
        12.0,
        Color {
            r: 255,
            g: 232,
            b: 148,
            a: 26,
        },
    );
    DrawTexturePro(
        texture,
        Rectangle {
            x: 0.0,
            y: 0.0,
            width: texture.width as f32,
            height: texture.height as f32,
        },
        Rectangle {
            x: cx - texture.width as f32 * 0.5,
            y: cy - texture.height as f32 * 0.5 + bob,
            width: texture.width as f32,
            height: texture.height as f32,
        },
        Vector2 { x: 0.0, y: 0.0 },
        0.0,
        WHITE,
    );
}

/// Draw one frame of a track, anchored so the sheet's `anchor_y * scale` lands
/// on `bottom`.  The whole sheet is scaled around the feet, so shrinking an
/// actor never moves its contact point with the floor.
///
/// Geometry is passed as `(frame_w, frame_h, anchor_y)` rather than a `Sheet`:
/// bosses use their own 384x256 sheets and would otherwise need a second copy
/// of this function.
#[allow(clippy::too_many_arguments)]
unsafe fn draw_frame(
    texture: Texture2D,
    geom: (f32, f32, f32),
    track: &Track,
    time: f32,
    center_x: f32,
    bottom: f32,
    flip: bool,
    tint: Color,
    scale: f32,
) {
    let (frame_w, frame_h, anchor_y) = geom;
    let count = track.count as f32;
    let raw = (time * track.fps) as i32;
    let index = track.start as i32 + raw.rem_euclid(count as i32);
    let width = frame_w;
    let mut source = Rectangle {
        x: index as f32 * width,
        y: 0.0,
        width,
        height: frame_h,
    };
    if flip {
        source.x += width;
        source.width = -width;
    }
    let dest_w = width * scale;
    let dest_h = frame_h * scale;
    let dest = Rectangle {
        x: center_x - dest_w / 2.0,
        y: bottom - anchor_y * scale,
        width: dest_w,
        height: dest_h,
    };
    DrawTexturePro(texture, source, dest, Vector2 { x: 0.0, y: 0.0 }, 0.0, tint);
}

/// One-shot timers live in `game.rs`; these are the seconds of animation each
/// covers.  The run cycle is four frames at 14 fps, so a full stride is 0.28 s.
const HURT_ANIM: f32 = 0.30;
const ATTACK_ANIM: f32 = 0.22;
const SKILL_ANIM: f32 = 0.40;

fn player_track(player: &Player) -> (&'static str, f32) {
    if player.hurt_time > 0.0 {
        // Two frames at 10 fps.
        ("hit", (1.0 - player.hurt_time / HURT_ANIM).max(0.0) * 0.2)
    } else if player.attack_time > 0.0 {
        // Four frames at 14 fps.  This used to multiply a 0..4 progress by the
        // track's fps again, which played the whole attack fourteen times
        // inside 0.22 s — the character vibrated instead of swinging.
        ("attack", (1.0 - player.attack_time / ATTACK_ANIM).max(0.0) * (4.0 / 14.0))
    } else if player.skill_time > 0.0 {
        // Four frames at 10 fps: exactly 0.40 s, which is the timer itself.
        ("skill", (1.0 - player.skill_time / SKILL_ANIM).max(0.0) * SKILL_ANIM)
    } else if !player.on_ground || player.dash_time > 0.0 {
        // The supplied sheets have no airborne pose; the second run frame reads
        // as a stride mid-air, which is what a platformer jump needs here.
        ("run", 0.25)
    } else if player.vx.abs() > 12.0 {
        ("run", player.anim)
    } else {
        ("idle", player.anim)
    }
}

/// Actor sheets share one 224x128 frame with the feet on y=120.
const GEOM_HERO: (f32, f32, f32) = (224.0, 128.0, 120.0);

/// A shelter vendor.  Same frame pipeline as the heroes, but each vendor keeps
/// its own sheet geometry, so a heavy supplier and a slight archivist can stand
/// at neighbouring stalls without sharing a hitbox or a baseline.
pub unsafe fn draw_vendor(
    bank: &SpriteBank,
    index: usize,
    track: &str,
    time: f32,
    center_x: f32,
    bottom: f32,
    scale: f32,
) {
    let index = index.min(VENDOR_COUNT - 1);
    let sheet = &VENDORS[index];
    let track = sheet.track(track);
    draw_frame(
        bank.vendors[index],
        (sheet.frame_w, sheet.frame_h, sheet.anchor_y),
        &track,
        time,
        center_x,
        bottom,
        false,
        WHITE,
        scale,
    );
}

pub unsafe fn draw_player(bank: &SpriteBank, player: &Player, hero: usize) {
    // 12 Hz, not 20: a fast strobe reads as a rendering glitch, a slower blink
    // reads as "you are still in i-frames".
    if player.invuln > 0.0 && (player.invuln * 12.0) as i32 % 2 == 0 {
        return;
    }
    let sheet = &HERO;
    let texture = bank.player[hero.min(HERO_COUNT - 1)];
    let center = player.rect.x + player.rect.w / 2.0;
    let bottom = player.rect.y + player.rect.h;
    let (name, time) = player_track(player);
    let track = sheet.track(name);

    DrawEllipse(
        center as c_int,
        (bottom + 1.0) as c_int,
        15.0 * ACTOR_SCALE,
        4.0 * ACTOR_SCALE,
        Color {
            r: 8,
            g: 4,
            b: 16,
            a: 120,
        },
    );

    draw_frame(
        texture,
        GEOM_HERO,
        &track,
        time,
        center,
        bottom,
        player.facing < 0.0,
        WHITE,
        ACTOR_SCALE,
    );

    // Dash afterimages read as motion without extra art.
    if player.dash_time > 0.0 {
        for (i, alpha) in [70u8, 42].iter().enumerate() {
            let offset = (i as f32 + 1.0) * 10.0 * ACTOR_SCALE * -player.facing;
            draw_frame(
                texture,
                GEOM_HERO,
                &track,
                time - 0.05 * (i as f32 + 1.0),
                center + offset,
                bottom,
                player.facing < 0.0,
                Color {
                    r: 110,
                    g: 236,
                    b: 248,
                    a: *alpha,
                },
                ACTOR_SCALE,
            );
        }
    }
}

/// A mark above an elite saying which affix it carries.
///
/// Four silhouettes, one per affix, so "what do I have to do here" is answered
/// by the body before the first shot lands: a ring that tightens as its cells
/// are shot away, a pair of bodies, a diamond that calls, a spiked core that
/// will burst.  Each one sits on a dark backing, because these are drawn over
/// neon at 10 px and an unoutlined shape on a purple elite is invisible.
unsafe fn draw_affix_mark(center: f32, y: f32, enemy: &Enemy) {
    let backing = Color {
        r: 10,
        g: 6,
        b: 18,
        a: 210,
    };
    let Some(affix) = enemy.affix else {
        // An elite with no affix only exists in debug scenes; keep the plain
        // violet pip so those still read as elite.
        DrawCircle(
            center as c_int,
            y as c_int,
            3.0,
            Color {
                r: 226,
                g: 168,
                b: 255,
                a: 235,
            },
        );
        return;
    };
    let (r, g, b) = affix.color();
    let color = Color { r, g, b, a: 255 };
    match affix {
        EliteAffix::Aegis => {
            // The ring grows upward as cells remain, so it never sits on the
            // health bar directly under it.
            let cells = enemy.affix_guard.max(0) as f32;
            let ring_y = y - cells * 1.2;
            let radius = 1.8 + cells * 1.2;
            DrawCircle(center as c_int, ring_y as c_int, radius + 1.2, backing);
            DrawCircleLines(center as c_int, ring_y as c_int, radius, color);
            DrawCircle(center as c_int, ring_y as c_int, 1.3, color);
        }
        EliteAffix::Split => {
            // Two bodies on a rail, not two floating dots: a bare pair reads as
            // a second set of eyes above the monster's own.
            DrawLineEx(
                Vector2 { x: center - 5.6, y },
                Vector2 { x: center + 5.6, y },
                5.0,
                backing,
            );
            DrawLineEx(
                Vector2 { x: center - 5.6, y },
                Vector2 { x: center + 5.6, y },
                2.2,
                color,
            );
            for side in [-1.0f32, 1.0] {
                DrawCircle((center + side * 5.6) as c_int, y as c_int, 3.4, backing);
                DrawCircle((center + side * 5.6) as c_int, y as c_int, 2.3, color);
            }
        }
        EliteAffix::Caller => {
            // A diamond, drawn as a polygon: `DrawTriangle` culls a clockwise
            // pair, and half a diamond is worse than none.
            DrawPoly(
                Vector2 { x: center, y },
                4,
                6.4,
                0.0,
                backing,
            );
            DrawPoly(Vector2 { x: center, y }, 4, 5.0, 0.0, color);
            DrawCircle(center as c_int, y as c_int, 1.4, backing);
        }
        EliteAffix::Burst => {
            for k in 0..4 {
                let angle = k as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
                let inner = Vector2 {
                    x: center + angle.cos() * 1.4,
                    y: y + angle.sin() * 1.4,
                };
                let outer = Vector2 {
                    x: center + angle.cos() * 5.6,
                    y: y + angle.sin() * 5.6,
                };
                DrawLineEx(inner, outer, 3.4, backing);
                DrawLineEx(inner, outer, 1.6, color);
            }
            DrawCircle(center as c_int, y as c_int, 1.5, color);
        }
    }
}

/// 状态标记: 血条上方一排小菱形，燃烧 / 减速 / 冻结各一格。
///
/// A 57 px machine is mostly dark steel, so washing the whole silhouette in a
/// colour reads as "a colour change", not as "on fire".  Three diamonds in the
/// element palette are legible at this size and cost nothing.
unsafe fn draw_status_pips(center_x: f32, y: f32, status: &crate::elements::Status) {
    let mut marks = [(false, Color { r: 0, g: 0, b: 0, a: 0 }); 4];
    if status.burn_t > 0.0 {
        marks[0] = (
            true,
            Color {
                r: 255,
                g: 132,
                b: 62,
                a: 240,
            },
        );
    }
    if status.shock > 0.0 {
        // 弧光用紫色，和灼热/冰结的橙、青分得开：三个颜色对应三种弹药，
        // 玩家扫一眼就知道身上挂着什么。
        marks[1] = (
            true,
            Color {
                r: 170,
                g: 132,
                b: 255,
                a: 245,
            },
        );
    }
    if status.chill > 0.04 {
        let ch = status.chill.clamp(0.0, 1.0);
        marks[2] = (
            true,
            Color {
                r: 150,
                g: 216,
                b: 255,
                a: (140.0 + 100.0 * ch) as u8,
            },
        );
    }
    if status.frozen() {
        marks[3] = (
            true,
            Color {
                r: 236,
                g: 252,
                b: 255,
                a: 255,
            },
        );
    }
    let mut cx = center_x;
    for (lit, color) in marks {
        if !lit {
            continue;
        }
        DrawPoly(
            Vector2 {
                x: cx,
                y,
            },
            4,
            2.7,
            45.0,
            color,
        );
        cx += 7.0;
    }
}

pub unsafe fn draw_enemy(bank: &SpriteBank, enemy: &Enemy) {
    if let Some(boss) = enemy.boss {
        draw_boss(bank, enemy, boss);
        return;
    }
    let (texture, sheet) = bank.enemy_art(enemy.kind, enemy.theme);
    let center = enemy.rect.x + enemy.rect.w / 2.0;
    // `rect` hugs the body, so the frame's floor line sits one float-lift lower.
    let bottom = enemy.rect.y + enemy.rect.h + enemy.float_lift;
    let float = enemy.float_lift > 0.0;

    if enemy.elite {
        // Elites read as purple even against the violet casters: a bright halo
        // sits behind the body before the tinted sprite goes over it.
        DrawEllipse(
            center as c_int,
            (bottom - enemy.rect.h * 0.5) as c_int,
            enemy.rect.w * 0.92,
            enemy.rect.h * 0.86,
            Color {
                r: 168,
                g: 74,
                b: 255,
                a: 74,
            },
        );
        DrawEllipse(
            center as c_int,
            (bottom - enemy.rect.h * 0.5) as c_int,
            enemy.rect.w * 0.55,
            enemy.rect.h * 0.5,
            Color {
                r: 226,
                g: 150,
                b: 255,
                a: 104,
            },
        );
    }

    DrawEllipse(
        center as c_int,
        (bottom + if float { 3.0 } else { 1.0 }) as c_int,
        (if float { 10.0 } else { 13.0 }) * enemy.rect.w / 50.0,
        3.0,
        Color {
            r: 8,
            g: 4,
            b: 16,
            a: if float { 80 } else { 118 },
        },
    );

    let track_name = if enemy.fire_timer < 0.16 { "attack" } else { "idle" };
    let track = sheet.track(track_name);
    // Sheets are authored facing right, the same as the hero sheets, so the
    // mirror turns on a leftward `dir`.  This used to flip on `dir > 0` and
    // only for the ground bodies, which made every monster walk backwards and
    // left the flyers permanently staring the wrong way.
    let flip = enemy.dir < 0.0;
    let scale = if enemy.elite {
        ACTOR_SCALE * 1.22
    } else {
        ACTOR_SCALE
    };
    draw_frame(
        texture,
        (sheet.frame_w, sheet.frame_h, sheet.anchor_y),
        &track,
        enemy.phase,
        center,
        bottom,
        flip,
        WHITE,
        scale,
    );
    if enemy.elite {
        // A translucent violet pass over the untouched art: multiplying the
        // tint would only darken the body, this keeps its own shading while
        // pushing the whole silhouette clearly purple.
        draw_frame(
            texture,
            (sheet.frame_w, sheet.frame_h, sheet.anchor_y),
            &track,
            enemy.phase,
            center,
            bottom,
            flip,
            Color {
                r: 196,
                g: 96,
                b: 255,
                a: 118,
            },
            scale,
        );
    }

    // 状态: 冰结把整具身体压成冷色，减速只是一层薄霜。 两遍都复用同一
    // 帧同一位置，所以不会引入新的对齐问题。
    if enemy.status.frozen() {
        draw_frame(
            texture,
            (sheet.frame_w, sheet.frame_h, sheet.anchor_y),
            &track,
            enemy.phase,
            center,
            bottom,
            flip,
            Color {
                r: 130,
                g: 226,
                b: 255,
                a: 168,
            },
            scale,
        );
        // 一层冰填满身体：只染纹理的话，深色钢件会越染越黑，看不出"冻住"。
        // 要用偏白的淡蓝把机体整体提亮，冰才会读成冰而不是阴影。
        DrawRectangle(
            enemy.rect.x as c_int,
            enemy.rect.y as c_int,
            enemy.rect.w as c_int,
            enemy.rect.h as c_int,
            Color {
                r: 198,
                g: 242,
                b: 255,
                a: 104,
            },
        );
        DrawRectangleLines(
            (enemy.rect.x - 1.0) as c_int,
            (enemy.rect.y - 1.0) as c_int,
            (enemy.rect.w + 2.0) as c_int,
            (enemy.rect.h + 2.0) as c_int,
            Color {
                r: 196,
                g: 246,
                b: 255,
                a: 190,
            },
        );
    } else if enemy.status.chill > 0.05 {
        draw_frame(
            texture,
            (sheet.frame_w, sheet.frame_h, sheet.anchor_y),
            &track,
            enemy.phase,
            center,
            bottom,
            flip,
            Color {
                r: 150,
                g: 232,
                b: 255,
                a: (24.0 + 70.0 * enemy.status.chill.clamp(0.0, 1.0)) as u8,
            },
            scale,
        );
    }

    if enemy.elite {
        // High enough to clear the health bar drawn five pixels below it.
        draw_affix_mark(center, enemy.rect.y - 11.0, enemy);
    }

    if enemy.hp < enemy.max_hp {
        let bar_w = (enemy.rect.w * 1.1).max(20.0);
        draw_bar(
            center - bar_w / 2.0,
            enemy.rect.y - 5.0,
            bar_w,
            enemy.hp as f32 / enemy.max_hp as f32,
        );
    }
    draw_status_pips(
        center - 7.0,
        if enemy.hp < enemy.max_hp {
            enemy.rect.y - 13.0
        } else {
            enemy.rect.y - 9.0
        },
        &enemy.status,
    );
    if enemy.hit_flash > 0.0 {
        DrawRectangleLines(
            (center - enemy.rect.w / 2.0) as c_int,
            (bottom - sheet.anchor_y * ACTOR_SCALE) as c_int,
            enemy.rect.w as c_int,
            (sheet.anchor_y * ACTOR_SCALE + 2.0) as c_int,
            Color {
                r: 255,
                g: 255,
                b: 255,
                a: 170,
            },
        );
    }
}

/// Boss rendering.  Three things separate it from a monster pass: its own
/// 384x256 sheet, a halo during the wind-up, and a death pose held instead of
/// looping.
/// Bosses are drawn at two thirds of the frame.  The sheets hold 240 px of art
/// (80 px drawn, blown up 3x), and at 1.0 that body stood nearly twice as tall
/// as the bosses the game shipped with -- it filled half the arena and hid the
/// telegraphs.  Two thirds keeps the blocks on whole screen pixels (3 * 2/3 = 2)
/// and lands the body at 160 px, which is close to the old 130 px silhouette.
const BOSS_SCALE: f32 = 2.0 / 3.0;

unsafe fn draw_boss(bank: &SpriteBank, enemy: &Enemy, boss: BossKind) {
    let sheet = boss.sheet();
    let texture = bank.boss_texture(boss, enemy.boss_variant);
    let geom = (sheet.frame_w, sheet.frame_h, sheet.anchor_y);
    let center = enemy.rect.x + enemy.rect.w / 2.0;
    let bottom = enemy.rect.y + enemy.rect.h;
    let dead = enemy.hp <= 0;

    // A boss shadow is wide and soft: it plants a 130 px body on the floor.
    DrawEllipse(
        center as c_int,
        (bottom + 2.0) as c_int,
        enemy.rect.w * 0.62,
        5.0,
        Color {
            r: 8,
            g: 4,
            b: 16,
            a: 150,
        },
    );

    if !dead && enemy.boss_timer > 0.0 {
        // Wind-up halo: the pattern is already decided, this is the tell.  The
        // ellipse hugs the body — a wider one reads as a room tint, not a tell.
        let beat = 0.55 + 0.45 * (enemy.phase * 14.0).sin().abs();
        DrawEllipse(
            center as c_int,
            (bottom - enemy.rect.h * 0.45) as c_int,
            enemy.rect.w * 0.62,
            enemy.rect.h * 0.58,
            Color {
                r: 255,
                g: 86,
                b: 120,
                a: (58.0 * beat) as u8,
            },
        );
    }

    // The roar: a shock ring leaving the body, and a pale pass on the frames
    // right after it starts, so the moment reads even in a busy room.
    let roaring = !dead && enemy.boss_break > 0.0;
    if roaring {
        let t = 1.0 - (enemy.boss_break / BOSS_BREAK_TIME).clamp(0.0, 1.0);
        let cy = bottom - enemy.rect.h * 0.45;
        let radius = enemy.rect.w * 0.42 + t * 210.0;
        // Two rings and a wash: the room is molten orange, so a single thin
        // pink line would drown in the backdrop.
        DrawEllipse(
            center as c_int,
            cy as c_int,
            radius * 1.02,
            radius * 0.46,
            Color {
                r: 190,
                g: 232,
                b: 255,
                a: (28.0 * (1.0 - t)) as u8,
            },
        );
        DrawEllipseLines(
            center as c_int,
            cy as c_int,
            radius,
            radius * 0.44,
            Color {
                r: 226,
                g: 246,
                b: 255,
                a: (235.0 * (1.0 - t).powi(2)) as u8,
            },
        );
        DrawEllipseLines(
            center as c_int,
            cy as c_int,
            radius * 0.58,
            radius * 0.44 * 0.58,
            Color {
                r: 255,
                g: 255,
                b: 255,
                a: (150.0 * (1.0 - t)) as u8,
            },
        );
    }

    let track_name = if dead {
        "death"
    } else if enemy.boss_timer > 0.0 {
        // The crown sheet has no cast row; its attack pose carries the tell.
        if sheet.tracks.iter().any(|track| track.name == "cast") {
            "cast"
        } else {
            "attack"
        }
    } else if enemy.boss_pose > 0.0 {
        "attack"
    } else {
        "idle"
    };
    let track = sheet.track(track_name);
    let time = if dead {
        // Hold the last death frame instead of looping back to a standing pose.
        let last = (track.count as f32 - 0.01) / track.fps;
        (BOSS_DEATH_TIME - enemy.death_t).min(last)
    } else if enemy.boss_pose > 0.0 {
        BOSS_POSE_TIME - enemy.boss_pose
    } else {
        enemy.phase
    };

    // The second phase is a cold aura, not a tint.  A multiply can only
    // darken, and darkening a sheet over a molten backdrop turns it to mud;
    // a glow behind the body reads as a change of temperature without
    // touching the art.
    if enemy.boss_broken && !dead {
        let pulse = 0.55 + 0.45 * (enemy.phase * 3.1).sin().abs();
        let cy = bottom - enemy.rect.h * 0.45;
        DrawEllipse(
            center as c_int,
            cy as c_int,
            enemy.rect.w * 0.78,
            enemy.rect.h * 0.62,
            Color {
                r: 70,
                g: 190,
                b: 255,
                a: (78.0 * pulse) as u8,
            },
        );
    }

    draw_frame(texture, geom, &track, time, center, bottom, false, WHITE, BOSS_SCALE);

    // A cold ring on the floor, drawn after the body so it stays crisp: the
    // one mark that says "second phase" even when the boss is mid-silhouette.
    if enemy.boss_broken && !dead {
        let pulse = 0.55 + 0.45 * (enemy.phase * 3.1).sin().abs();
        DrawEllipseLines(
            center as c_int,
            (bottom + 1.0) as c_int,
            enemy.rect.w * 0.62,
            enemy.rect.h * 0.20,
            Color {
                r: 150,
                g: 232,
                b: 255,
                a: (120.0 * pulse) as u8,
            },
        );
    }

    if roaring {
        let t = 1.0 - (enemy.boss_break / BOSS_BREAK_TIME).clamp(0.0, 1.0);
        draw_frame(
            texture,
            geom,
            &track,
            time,
            center,
            bottom,
            false,
            Color {
                r: 255,
                g: 236,
                b: 246,
                a: ((1.0 - t).powi(2) * 165.0) as u8,
            },
            BOSS_SCALE,
        );
    }

    // 状态标记挂在血条读数旁边，而不是画在 192 px 的身体上：区主的身体
    // 太大，一块色块会被读成场景光。
    draw_status_pips(center - 7.0, enemy.rect.y - 9.0, &enemy.status);

    if enemy.hit_flash > 0.0 && !dead {
        // A short pale pass: readable hit feedback for a body that is too big
        // to move, without an additive blend mode.
        draw_frame(
            texture,
            geom,
            &track,
            time,
            center,
            bottom,
            false,
            Color {
                r: 255,
                g: 245,
                b: 255,
                a: 90,
            },
            BOSS_SCALE,
        );
    }

    if enemy.status.frozen() {
        // 冰结 on a keeper: the whole slab goes cold.  A freeze here is short,
        // so the tint has to be unmistakable rather than subtle.
        draw_frame(
            texture,
            geom,
            &track,
            time,
            center,
            bottom,
            false,
            Color {
                r: 130,
                g: 226,
                b: 255,
                a: 150,
            },
            BOSS_SCALE,
        );
        DrawRectangle(
            enemy.rect.x as c_int,
            enemy.rect.y as c_int,
            enemy.rect.w as c_int,
            enemy.rect.h as c_int,
            Color {
                r: 198,
                g: 242,
                b: 255,
                a: 76,
            },
        );
        DrawRectangleLines(
            enemy.rect.x as c_int,
            enemy.rect.y as c_int,
            enemy.rect.w as c_int,
            enemy.rect.h as c_int,
            Color {
                r: 196,
                g: 246,
                b: 255,
                a: 150,
            },
        );
    } else if enemy.status.chill > 0.05 {
        draw_frame(
            texture,
            geom,
            &track,
            time,
            center,
            bottom,
            false,
            Color {
                r: 150,
                g: 232,
                b: 255,
                a: (18.0 + 58.0 * enemy.status.chill.clamp(0.0, 1.0)) as u8,
            },
            BOSS_SCALE,
        );
    }
}

pub unsafe fn draw_pickup(bank: &SpriteBank, pickup: &Pickup, hot: bool) {
    let texture = bank.weapon_texture(pickup.roll.kind);
    let bob = (pickup.phase * 3.0).sin() * 2.0;
    let w = texture.width as f32;
    let h = texture.height as f32;
    let cx = pickup.rect.x + pickup.rect.w / 2.0;
    // In reach: the halo pulses and the gun lifts a couple of pixels, so the
    // prompt in the HUD has something on the floor to point at.
    let lift = if hot { 2.0 } else { 0.0 };
    let pulse = if hot {
        0.72 + 0.28 * (pickup.phase * 4.0).sin()
    } else {
        0.0
    };
    let x = cx - w / 2.0;
    let y = pickup.rect.y + pickup.rect.h / 2.0 - h / 2.0 + bob - lift;
    // Each gun has its own colour, so the halo tells two pickups apart even
    // when they share the same sprite.
    let (ar, ag, ab) = pickup.roll.accent();

    // The last few seconds blink, faster as the clock runs out: a gun that
    // vanishes without warning is worse than one that is obviously leaving.
    // The blink only dims to about half, though — a warning you cannot see is
    // just a gun that disappeared early — and the real fade is the last 0.6 s.
    let fade = if pickup.life >= PICKUP_FADE {
        1.0
    } else {
        let t = (pickup.life / PICKUP_FADE).clamp(0.0, 1.0);
        let hz = 7.0 + (1.0 - t) * 11.0;
        let blink = 0.72 + 0.28 * (pickup.life * hz).sin();
        let dim = 0.5 + 0.5 * t;
        let out = (pickup.life / 0.6).clamp(0.0, 1.0);
        dim * blink * out
    };
    let lit = |base: f32| (base * fade).clamp(0.0, 255.0) as u8;

    if hot {
        DrawCircle(
            cx as c_int,
            (y + h / 2.0) as c_int,
            (w * 0.95) as c_float,
            Color {
                r: ar,
                g: ag,
                b: ab,
                a: lit(34.0 + 26.0 * pulse),
            },
        );
    }

    // Soft halo instead of a box: loot on a dark floor needs light, not a frame.
    DrawCircle(
        cx as c_int,
        (y + h / 2.0) as c_int,
        (w * 0.72) as c_float,
        Color {
            r: ar,
            g: ag,
            b: ab,
            a: lit(22.0),
        },
    );
    DrawCircle(
        cx as c_int,
        (y + h / 2.0) as c_int,
        (w * 0.48) as c_float,
        Color {
            r: ar,
            g: ag,
            b: ab,
            a: lit(38.0),
        },
    );
    DrawEllipse(
        cx as c_int,
        (pickup.rect.y + pickup.rect.h + 2.0) as c_int,
        11.0,
        3.5,
        Color {
            r: 30,
            g: 220,
            b: 230,
            a: lit(70.0),
        },
    );
    // 稀有度外环: a 制式 gun has no ring, so the plain gun on a floor still
    // reads as plain from across the room.  Three arcs instead of a closed
    // circle keep it from looking like a shield pickup.
    if pickup.roll.rarity != Rarity::Stock {
        let (rr, rg, rb) = pickup.roll.rarity.color();
        let spin = pickup.phase * if hot { 52.0 } else { 14.0 };
        let ring_alpha = lit(if hot { 168.0 } else { 86.0 });
        let center = Vector2 {
            x: cx,
            y: y + h / 2.0,
        };
        let radius = w * 0.58;
        for k in 0..3 {
            let start = spin + k as f32 * 120.0;
            DrawRing(
                center,
                radius,
                radius + 2.0,
                start,
                start + 64.0,
                18,
                Color {
                    r: rr,
                    g: rg,
                    b: rb,
                    a: ring_alpha,
                },
            );
        }
    }

    DrawTexturePro(
        texture,
        Rectangle {
            x: 0.0,
            y: 0.0,
            width: w,
            height: h,
        },
        Rectangle {
            x,
            y,
            width: w,
            height: h,
        },
        Vector2 { x: 0.0, y: 0.0 },
        0.0,
        Color {
            r: 255,
            g: 255,
            b: 255,
            a: lit(255.0),
        },
    );
}

/// Floor loot: a 21 px icon with its own coloured halo.  Smaller and quieter
/// than a weapon pickup on purpose, so a floor strewn with drops still reads.
pub unsafe fn draw_drop(bank: &SpriteBank, drop: &Drop) {
    let texture = bank.drop_texture(drop.kind);
    let (r, g, b) = drop.kind.glow();
    let bob = (drop.phase * 0.9).sin() * 1.5;
    let w = texture.width as f32;
    let h = texture.height as f32;
    let cx = drop.rect.x + drop.rect.w / 2.0;
    let x = cx - w / 2.0;
    let y = drop.rect.y + drop.rect.h / 2.0 - h / 2.0 + bob;

    // One soft halo + one contact shadow: enough lift to find it, not enough to
    // fight the weapon pickups for attention.
    DrawCircle(
        cx as c_int,
        (y + h / 2.0) as c_int,
        (w * 0.66) as c_float,
        Color { r, g, b, a: 26 },
    );
    DrawEllipse(
        cx as c_int,
        (drop.rect.y + drop.rect.h + 1.0) as c_int,
        8.0,
        2.5,
        Color { r, g, b, a: 60 },
    );
    DrawTexturePro(
        texture,
        Rectangle {
            x: 0.0,
            y: 0.0,
            width: w,
            height: h,
        },
        Rectangle {
            x,
            y,
            width: w,
            height: h,
        },
        Vector2 { x: 0.0, y: 0.0 },
        0.0,
        WHITE,
    );
}

/// Small copy of a weapon icon, used by the HUD.
pub unsafe fn draw_item_icon(bank: &SpriteBank, kind: WeaponKind, x: f32, y: f32, height: f32) {
    let texture = bank.weapon_texture(kind);
    let tw = texture.width as f32;
    let th = texture.height as f32;
    let width = tw * (height / th.max(1.0));
    DrawTexturePro(
        texture,
        Rectangle {
            x: 0.0,
            y: 0.0,
            width: tw,
            height: th,
        },
        Rectangle {
            x,
            y,
            width,
            height,
        },
        Vector2 { x: 0.0, y: 0.0 },
        0.0,
        WHITE,
    );
}

unsafe fn draw_bar(x: f32, y: f32, width: f32, ratio: f32) {
    DrawRectangle(
        x as c_int,
        y as c_int,
        width as c_int,
        3,
        Color {
            r: 12,
            g: 8,
            b: 20,
            a: 220,
        },
    );
    DrawRectangle(
        x as c_int,
        y as c_int,
        (width * ratio.clamp(0.0, 1.0)).max(1.0) as c_int,
        3,
        Color {
            r: 255,
            g: 59,
            b: 92,
            a: 255,
        },
    );
}

unsafe fn load_png(bytes: &[u8]) -> Texture2D {
    let kind = CString::new(".png").unwrap();
    let image = LoadImageFromMemory(kind.as_ptr(), bytes.as_ptr(), bytes.len() as c_int);
    let texture = LoadTextureFromImage(image);
    UnloadImage(image);
    SetTextureFilter(texture, TextureFilter::TEXTURE_FILTER_POINT as i32);
    texture
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_boss_variant_gets_a_readable_marker_colour() {
        let mut seen: Vec<(u8, u8, u8)> = Vec::new();
        for variant in 0..32 {
            let (r, g, b) = boss_accent(variant);
            // The chip sits on the near-black route panel, so it has to carry
            // some light of its own rather than blend into the frame.
            assert!(
                r.max(g).max(b) >= 150,
                "variant {variant} marker is too dark: {:?}",
                (r, g, b)
            );
            if variant > 0 {
                assert!(
                    !seen.contains(&(r, g, b)),
                    "variants share a marker colour at {variant}: {:?}",
                    (r, g, b)
                );
                seen.push((r, g, b));
            }
        }
    }
}
