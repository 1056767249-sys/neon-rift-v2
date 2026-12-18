# Neon Rift V2

A cyberpunk platform roguelite for Gizlet OS and desktop: a 640x480 viewport onto a 1280x480 combat world. It opens on a boot cut-scene, hands over to a three-row title, and drops you in a disaster shelter where the map board, roster, talents and supply stall are all places you walk between. Then: run, jump, shoot, dash, clear rooms, swap weapons, die, bank echoes and return stronger.

The project follows `gizlet/skill` at commit `2f76ee12acfa84d75ff9385fe3c80b717067f6e2`.

## Scope

- Three screens before the first shot: a skippable boot cut-scene (signal handshake, a rift
  tearing the grid open, the wordmark), a title with 开始游戏 / 存档 / 设置, and 灾民临时聚集地 —
  the shelter hub.  The hub is a 1280 px boardwalk camp you walk freely, not a menu grid: six
  stalls stand shoulder to shoulder along it, 地图 / 角色 / 天赋 / 商店 / 存档 / 设置, with a campfire
  at the entrance, string lights between the counters, and a rest tent with sleeping rolls at the
  far end; the camera follows the hero and scrolls, and a keeper
  only bows and opens their terminal once you actually walk up to that counter and press A.
  Each counter opens a terminal panel over the camp instead of pushing a menu onto a list.  The hub is
  where a run is armed: the map board shows the seven floors, the finale who holds the last one,
  and the supplies waiting for you, and its button walks you through the rift.
- Every stall has a keeper, and the keeper is the option.  One person stands at the right end of
  each counter: the route guide with a rolled survey map, the archivist with a clipboard and a data
  plug at the temple, the hooded firekeeper holding a talent shard, the supplier behind a supply tin,
  the scribe with a field terminal and the tinker with a wrench.  All six wear the same horizontal
  visor strip — one dark shell, a lit scan line, clamped ends — so they read as one crew out of one
  crate; only the lens colour changes, cyan / green / magenta / amber / violet / yellow.  The glass
  is also where each keeper's light lives: one glint travels it, left to right on the guide, right
  to left on the scribe's running log, two stops and a pause on the archivist and the firekeeper
  (whose halo breathes behind the band), and not at all on the supplier, so a single steady band
  keeps the row from turning into a light show.  They are built by `scripts/gen_vendors.py` with the
  same rig as the cast — chibi proportions, fat outline, two or three tones per material, cyan rim
  light — so a vendor reads as the same art as the hero standing across from them.  Each one idles while the hero is elsewhere, and bows once — hand to
  chest, weight forward, head down — when the hero walks up to their counter, then settles back into
  the idle loop; the footer names who you are talking to.
- Seven characters, each with its own pose track, own passive and own X button.  The roster terminal
  shows the passive, the skill, the cooldown and the four numbers the run would start with, so a
  character can be judged before it is bought:

  | Hero | Role | Passive | Skill (cooldown) |
  |---|---|---|---|
  | 凛 | 均衡 | 制式武装 — +1 gun damage | 电磁脉冲弹 18 s: clears the nearby barrage, stuns bodies inside 120 px |
  | 苔原 | 资源 | 数据掠夺 — +40% coins, +30% drop luck | 碎片虹吸 22 s: pulls every loose coin and gun to the boots, 4 s sprint |
  | 缄默 | 隐匿 | 数字虚化 — one killing blow per run becomes a shadow | 幽灵潜行 20 s: 3 s invisible and untouchable, +50% damage while it lasts |
  | 锤骨 | 重装 | 义体重甲 — +4 shield cap, −1 damage taken, −12% speed | 壁垒冲击 25 s: a 240 px shoulder charge, invulnerable, shoves the lane clear |
  | 紫萝 | 增幅 | 裂隙共鸣 — +1 damage per 8 points of build | 畸变爆发 24 s: 8 s of +50% damage and +40% fire rate, then −1 max health |
  | 赤鸦 | 猎杀 | 轮回记忆 — +1 damage per 8 kills in the room, reset at the door | 亡者回响 21 s: one wave across the whole room, 3 damage a body |
  | 夜刃 | 双轨 | 二元共存 — −2 max health, +5 shield cap, −28% dash cooldown | 裂隙折跃 16 s: 180 px blink through fire, then 4 s of +30% damage |

  Two are open from the first boot; the other five are bought at the roster terminal for 90 to 240
  echoes, which is what a run's payout is for after the first clear.  The pick is saved with the
  profile, so the shelter, the title and the run all show the same hero.
- 888 named rooms: eight painted themes crossed with nine platform skeletons (单层台地,
  双层回廊, 阶梯井, 断口坑, 双塔台, 长桥, 高层天棚, 三段台, 环巢), four room rules
  (常规 / 伏击 / 富集 / 蚀变) and four depths (浅层 / 深层 / 核层 / 末层).  The variant
  number carries all three multipliers, so every room in the pool is a different
  combination of place, shape, rule and depth; a room's name is its landmark plus the
  grade it sits on (雨夜天桥, 雨夜天桥·三).  Each backdrop is pixelised onto
  the same 3x3 grid as the actors.  A variant keeps its theme's weather, material, bestiary and
  guns, but walks a different silhouette and re-grades the painting; the theme rotates the skeleton
  order, so two themes never share a layout at the same variant number.  Each floor owns one theme
  and rolls its own variants from that theme's 111, so a run walks the eight cities in order and
  each one is drawn by its own weather layer: 霓虹街道 (rain), 崩塌晶格 (falling rubble),
  熔核圣坛 (embers), 静谧墓园 (fog), 雷暴港区 (lightning), 漩涡回廊 (data motes),
  废弃站台 (dust), 裂隙外围 (a tearing seam).
- Every room is two viewports wide (1280x480 world, 640x480 camera window).  Each skeleton mirrors
  its ledges into the far half inside their own tier and puts a connector across the seam at every
  height it uses, so a two-tier room is climbable on both sides.  Nothing is pre-placed on the
  floor: loot and guns both come off a body, and a gun drawn from the room's own pool lands on the
  surface beneath the corpse.  The camera follows the hero, the
  painted backdrop scrolls at quarter speed, and a full-width bar above the action row shows the
  visible window, the hero, the exit and every hostile still standing off screen.
- Each room owns a material, and each platform picks a shape from it: 霓虹街道 gets neon steel
  slabs, crates and grates, 崩塌晶格 gets crystal rings, pillars and slabs, 熔核圣坛 gets slag
  slabs, grates and pillars, and so on for bone, rusted steel, data and concrete. The shapes are
  shuffled on every room load, so the same room never repeats the same silhouette, and a seed
  moves the rivets, cracks and moss around on each slab. A fresh launch reshuffles them again.
- Each room also has its own way out: a rolling shutter under a neon sign, a crystal fissure, a
  blast iris, a tomb arch, a container door, a data vortex and a platform turnstile. The gate stays
  in the same spot on the right wall, so the route reads the same but the place tells you where
  you are.
- The whole UI is Chinese, drawn from two embedded glyph atlases (16 px for menus and cards, 14 px for
  the permanent HUD) so it renders without system fonts.
- The HUD is two rows tall, not four.  Every top block puts its label, its bar and its number on one
  line, the bottom bar stacks skill, dash and gun in two, and both run on the 14 px atlas — a 44 px
  block instead of 76, a 42 px action bar instead of 48, leaving 22 more pixels of street above the
  hero.  The 14 px set is re-typeset from Unifont rather than downscaled from the 16 px one, because
  a 0.75 scale drops whole one-pixel strokes out of Chinese glyphs; 12 px was tried and the strokes
  clumped, so the HUD stops at 14.
- Every plate in the game is drawn through one shared chrome in `src/widgets.rs`: a cut top-right
  corner, a two-tone top rule, a lit left spine and a hairline edge.  The three HUD blocks, the
  build strip, the boss banner and the three action blocks sit on one fixed column grid
  (8 / 202 wide / 9 gap), the draw starts from the cell rather than from a hand-placed x, and a
  selection is three nested outlines that pull the card off the plate instead of a brighter fill —
  so the card you are on reads at a glance while the unselected ones stay flat.  The four choice
  overlays (增幅 / 武器房 / 补给站 / 路线) share the same masthead, the same 160 px card and the same
  button band, and the six shelter terminals share the same 24 px title with a lit rule under it.
- A run is seven floors.  Each floor grows its own room map: nine by seven cells, 5 to 12
  rooms branched out from the entrance, four-way doors that only open once the room is
  clear, and a boss cell at the far end.  Walking back through cleared rooms is allowed;
  the boss is the only door that leads down.  The room you are in shows its own exits —
  a doorway on either end and a shaft in the middle of the floor — so the shape of the
  floor is written on the wall instead of in a menu.  Every empty cell rolls one of twelve room
  types, so a floor can hold 武器房, 奖励房, 试炼房, 事件房, 诅咒房 or 藏宝房 beside the usual
  combat and 增幅 rooms; the first floor deals from a shorter table (no risk, no curse) and the
  deep floors widen theirs.  A 武器房 offers three rolled guns of different models,
  all at least 调校 and one of them guaranteed 稀有, a 诅咒房 grants a stronger
  boon at the cost of one shield cap, a 试炼房 pays double only if its rule is kept, and a 藏宝房
  scatters four guaranteed drops after a short guard wave.  事件房 no longer opens a shop: it draws one
  of four faces — 漂泊商人, 迷路探员, 裂隙祭坛, 记忆终端 — and every face sells two trades with the
  price printed on the row (2 health for a gun from this room's pool, 35 coins for a boon, 2 shield cap
  for 50 coins and a point of damage, and so on).  Prices are checked before they are taken, so no
  trade can empty the bar it draws from; a row sells once and B walks out.
- The seven floors are the plan's seven chapters: 序章 末班车, then 第一章 霓虹街巷 through 第五章
  静电码头, ending at 终章 裂隙核心.  Entering a room slides a chapter card in for two and a half
  seconds — name, region, one line of setting, and who holds the end of that region — and the pause
  board, the map board's 序/一/二/三/四/五/终 marks and the settlement sheet all read that one table.
- Every floor ends in its own keeper: the boss cell holds the body the run rolled, and the keeper
  is the chapter's own name — 无人守门, 广告巡猎者, 删除执刀人, 狂欢主神, 亡忆集合体, 码头无面者,
  原始回响.  Each one says a single line when it steps in (the banner holds it under the floor for
  seven seconds, then clears out of the way of its feet), runs at a fraction of the finale's health that grows with depth (52% on the
  first floor, 100% on the last), and pays 12 → 48 coins instead of one flat boss purse.  Clearing
  it opens the way down instead of the next room, so the seven chapters are seven descents rather
  than seven doors of one corridor.
- The last door is not a door.  Behind it the core asks the only question it has — 你还要再回来几次 —
  and three answers stand on the table.  封口 seals the rift and files every memory with it; 接管 wires
  the rift into the city and lets it stay; 不回答 is the hidden one.  The first two are choices and are
  always open.  The hidden answer stays locked until the archive cabinet holds all seven chapters and
  the run was walked by 缄默.  Each answer lights one neon sign in the station (平静的灯 / 不熄的城 /
  无铭) and is written to the save once; the walker also leaves a permanent cell of rift energy, so
  every later run starts one shield wider.
- The archive cabinet is the route itself: one filed bit per chapter left behind, drawn as 序..终 on
  the map board with a lit dot once filed, and a 档案 n/7 readout on the finale band.  A run that
  stops in chapter four leaves the last three slots dark.  The 档案 stall opens the same cabinet as
  three drawers — seven chapter folders with their keeper's name, eight achievement lamps, and the
  ledger — with eight lamps lit from what the save actually recorded: first run, all seven chapters,
  all three answers, a 20-chain, 800 echoes in one run, eight weapon swaps in one run, both gate
  three keepers in one run, and the walker ending.  A lit lamp is never extinguished; an unlit one shows
  how far along it is (档案 3/7, 连击 12/20).
- The run is settled at the shelter, not at the first door: the map board rolls the finale's body
  and its palette, the omen it will play and the three elite affixes, and prints all four before
  the hero steps in.  The floors themselves are grown on arrival — a room map cannot be promised
  before it exists — so what the board promises is who waits at the bottom, not the shape of the
  walk.  Wandering back to the title keeps that plan; the next run rolls a new one.
- Combat nodes roll 2–5 waves of 10 monsters and close with one violet elite; the elite node is
  three elites plus a short escort. 风险节点 strips the shield on entry, folds one elite into each
  of its two waves, and pays double coins plus a free 增幅 on clear.
- Every painted room owns its cast: two monsters, always the same two, in the same ten stalls
  (five columns, the back row offset by half a column).  The data room is the deliberate exception
  at three.  A wave no longer rolls its bodies from the whole bestiary, so a room reads as its own
  encounter instead of a reshuffled soup.
- Player shots carry a light aim assist: a shot bends toward the nearest body ahead within 200 px at
  1.8 rad/s (about a 170 px turning radius at 300 px/s) without changing speed, and never turns
  around for something behind the muzzle.  It redeems a near miss, it does not aim for you.
- Monsters walk instead of teleporting: one continuous pace ramp from a brisk 104 px/s across a long
  gap down to a 26 px/s approach within reach, a stand-off ring so a pack surrounds the hero rather
  than stacking on them, and every body turns to face the hero on every frame.  Nothing opens fire
  from beyond 380 px, so the half of the room the camera is not showing cannot snipe.
- Every elite carries one of four affixes, and a pack deals them without repeats, so a violet body
  is a question rather than a longer health bar. 护壁 puts three cells in front of the body that eat
  whole hits and grow back after 3.4 s untouched; 分裂 dies into two smaller copies; 号令 calls a
  monster of its own kind every 6 s; 爆裂 leaves a twelve-shot ring where it fell. Each one is drawn
  above the head (a ring that tightens as cells break, a pair of bodies, a diamond, a spiked core),
  named in the wave line and in the elite node's arrival toast, and pays six extra coins.
- The bounty is dealt at the start of the run, not in the room: the shelter board lists the three
  elite affixes the run will field, each with a one-line answer, and the 精英 room's arrival toast
  repeats those notes as the pack walks in.  The same board names the finale and wears that
  variant's palette colour, so the last fight is known before the first door opens.
- The finale has two halves.  At half health the boss roars once: it stops firing for a beat,
  the field of shots it had built up is wiped, two bodies walk in, the screen jolts, and the gauge
  turns from pink to hot with a 二阶段 label.  From then on it carries a cold aura and a pale ring
  on the floor, so the second half is a different body to read rather than the same one sped up.
- The finale also carries one omen per run: the weather of the last fight, dealt with the plan and
  printed on the shelter board and beside the keeper's name on the boss gauge.  疾行 closes the gap
  between patterns while leaving the wind-up tell at full length; 回响 lands every pattern a second
  time a beat later; 群鸦 walks a body in every eight seconds whatever the script is doing; 游走
  takes the boss off its anchor so it stalks the player at a standoff instead of swaying in place.
  Omens touch neither the eight scripts nor the palette, so the eight fights stay learnable while the
  last door still asks a different question each run.
- Eight boss bodies, all hand-pixeled neon machines on an 80x80 grid blown up 3x: 钟渊 (bell with a
  lens in its mouth, violet), 阴极 (wide CRT on six crab legs, teal), 霜刃 (tall frame, armour skirt
  and a light blade, ice), 骸冠 (cabinet crowned with steel teeth, magenta), 雨幕 (layered shroud
  with a slit pupil, green), 轨噬 (a quadruped whose jaws *are* the rail gun, amber), 巢母 (floating
  hive shell on a hover skirt, lime), 双生 (two machines welded at the seam, clean half and rusted
  half, cyan).  Each carries one neon accent and one script: a slow ring, an aimed fan, a blink-cut,
  a closing circle, rain columns, a heavy bolt over low rounds, a rotating spiral, and two fans that
  cross in front of the body.  Every sheet is fourteen poses — four idle, four attack, two wind-up,
  four death — so each body bobs, fires, charges and breaks apart on its own frames.

- Thirty-six weapons, all of them dropped by monsters (one in fourteen trash kills, every elite),
  each with its own projectile silhouette: 脉冲手枪,
  霓虹霰弹, 穿甲长枪, 三联重炮, 紫电风暴, 裂地重炮, 幻光刃, 回旋环刃, 磁轨球, 相位光塔,
  铆钉连射, 双持脉冲, 钉刺弹, 蜂鸣飞弹, 铁砂倾泻, 破片霰铳, 光矛透甲, 铬合金弹头, 曲速飞镖,
  陨石核, 裂地榴炮, 液氮弹丸, 电弧穿刺, 离子串珠, 磁暴线圈, 闪耀棱镜, 虚空触须, 双生刃,
  电浆球, 黑洞核, 太阳耀斑, 中子脉冲, 虚空裂片, 光棱透镜, 持续射线, 棱晶穿透.
  Every room offers a pool of six and deals three of them out on each visit, so two runs
  through the same room hand out different guns.  Each gun also carries its own colour.
  On top of the model, every pickup rolls a rarity and up to three affixes: 过载核心 (damage),
  伺服击发 (fire rate), 磁轨膛线 (shot speed), 并联弹膛 (extra pellets), 穿甲弹芯 (pierce),
  校准瞄具 (crit chance), 虹吸导管 (health per N kills), 脉冲电容 (EMP cooldown) and the three
  elemental loads - 灼热弹头, 弧光弹头, 冰结弹头.  Rarity runs 制式 / 调校 / 稀有 / 原型 (zero to
  three affixes), is drawn from the floor's own table, and never drops below 调校 on an elite or in
  a 武器房, where the shelf also guarantees at least one 稀有.  The shop's 改装台 spends coins to
  reroll the gun in hand, so a good model with bad lines is worth fixing instead of replacing.
- 元素与抗性: the three loads are behaviour, not numbers.  灼热 keeps burning after the hit (about
  60-80% of a shot over three seconds), 弧光 pushes the target's trigger back and arcs 42% of the
  hit to the two nearest bodies, 冰结 slows the walk and the trigger on one clock and freezes the
  body solid once the chill fills.  Every one of the eight painted districts is weak to one element
  and warded against another - rain conducts (弱弧光), crystal insulates (抗弧光), the furnace is
  already hot (抗灼热) and hates a cold snap (弱冰结), the drains run water (弱弧光), and so on.
  A weakness multiplies damage by 1.5 and stretches the status by 1.6x; a ward cuts damage to 0.6,
  shortens the status to 0.3x and grounds the arc entirely.  The 武器房 cards print 克制 / 被抗 on
  the element tag so the choice is informed, the boss gauge prints 弱X 抗Y under the keeper's name,
  and the pause sheet repeats the load against the room's table.  Elemental shots also carry a
  coloured halo and a status pip over the body, so the fight reads without opening a panel.
- Six monsters, and every one of them is a machine: 巡弋机, 清道夫, 吞噬球, 虚空术士,
  雷暴云, 裂口者.  Each fills one behaviour slot (flying raider, ground charger, roller, caster,
  wide flyer, brawler) and each is hand-pixeled on a 32x32 grid, blown up 3x with NEAREST and
  anchored to the same 224x128 frame as the rest of the cast.  The house rule for the look is
  "mean but cute": oversized head, eye a third of the face, a brow plate cutting into the eye, steel
  triangular teeth, stubby legs, rivets and an antenna, one neon accent per machine.
- Eight paints, one per painted room: wet galvanised steel and teal for 雨街, warm concrete dust
  and hazard orange for 塌楼, scorched casings and embers for 灰烬, frozen enamel and pale cyan for
  冷雾, storm violet for 雷暴, server green for 数据区, dust ochre for 尘室, rift magenta for 裂隙.
  Forty-eight sheets come out of `scripts/gen_robot_enemies.py` (six bodies x eight paints), about
  115 KiB in total, so the same body reads as a different factory's product one room over.
- In-run build: sixty upgrade cards across eight families - damage, fire rate, split shot,
  pierce, crit, leech, shield and move speed.  Every card carries its own potency and stack cap,
  so a half-strength card that stacks five times and a double-strength card that stacks twice
  are different builds.  Cards are picked three-at-a-time at 增幅节点.
- Every family has two milestones: three points in it opens the first, seven the second.  They are
  not extra cards - they are what the points were already worth, paid out as a rule change
  (淬火弹芯 damage, 多膛并联 an extra body, 应激立场 sweeping the volley when the shield breaks,
  破风 turning a dash into a shove).  The 增幅 cards print their family progress and call out the
  unlock before you commit, and the pause board keeps all eight pips on one row.
- Two currencies: 数据币 (per-run, spent at 补给站) and 残响 (permanent, spent at the 天赋 terminal).
  The stall now carries five rows: 急救包, 护盾电池, 弹道校准, 增幅芯片 and 改装台 — the last one
  rerolls the affixes on the gun in hand, turning coins into a second chance at a good roll.
- Floor loot: seven kinds — 能量垫, 晶核, 数据卡, 急救包, 护盾电池, 熔核 and 宠物蛋 — all of it
  off a body, with a short magnet radius.
- **Pet eggs and companions** (the Neon Abyss loop): trash rarely and elites often drop an egg,
  which floats behind the hero until a cleared room gives it a 45% hatch roll.  A failed hatch
  keeps the egg and raises its odds by 20% each room, so no run ends with an egg that never tried.
  Six kinds hatch — 追踪萤 (homing fire), 壁垒虫 (a wide body that eats bullets aimed at you),
  拾荒蛾 (wider pickup magnet), 血蛭 (heals every few kills), 电弧精 (periodic chain zap) and
  哨戒炮 (a straight shot along your facing).  Each has health, so incoming fire can kill it, and
  all companions share a kill-XP counter: level two at 10 kills, evolution at 30 with a visible
  ring and faster attacks.  Every pet has a matching 增幅 family — its power scales 1.15x / 1.3x
  as that family reaches tier I / II, so a build changes how the whole squad behaves.  Up to four
  pets and four eggs ride along, drawn from `scripts/gen_pets.py` pixel art and tracked in a small
  HUD strip under the 增幅 bar.  Eggs and pets live for one run only.
- Kill chains with a 1.8 s window, screen shake, room clear payouts and an S/A/B/C end rating.
- Permanent upgrades at the 天赋 terminal: vitality, damage and dash cooldown, five tiers each.
  The 商店 stall sells one-run supplies for 残响 — shield battery, spare magazine (+15 coins on
  arrival) and field ration (+1 max HP) — three of each, spent the moment the run starts.
- Settings live on the same hub (and on the title): effect density, screen shake, moving weather
  and a 60 / 120 / 144 / 240 target frame rate.  Saving is automatic after every settlement; the
  存档 board shows the file name, the totals and a two-step 清除进度 that keeps your settings.
- Versioned save under `GIZLET_SAVE_DIR`; echoes survive death and v1 saves migrate automatically.
- Frame-by-frame sprite animation plus procedural secondary motion: every character and enemy runs a
  hand-authored pose track (idle breath, four-frame run, jump, dash with afterimages, muzzle kick,
  hover, shamble, float), and the seven heroes layer a continuous two-step bounce, forward lean,
  landing squash and per-shot recoil over those frames at 60 fps; running and gunning keeps the run
  cycle with the kick added, so nobody slides in a frozen firing pose.  Rebuilt at runtime from
  slices of the cut sprites so no extra art is needed.
- HUD, hit feedback, health bars, exit prompts and A/B-first controls for R36S.

## Setup

Toolchain versions used here: Rust 1.100.1, Cargo 1.100.1, Python 3.13, CMake 4.4.4. For desktop builds, raylib-sys builds its own raylib. For Gizlet OS, install the `aarch64-unknown-linux-gnu` target and set `GIZLET_RAYLIB_LIB` to the directory containing runtime 1's `libraylib.so`.

```sh
rustup target add aarch64-unknown-linux-gnu
```

`scripts/package.sh` normally drives `scripts/zig-cc`, a POSIX sh wrapper. Windows cannot exec that, so build the native driver once and point Cargo at it:

```sh
cc -O2 -o build/zig-cc.exe scripts/zig-cc-win.c
python -m pip install ziglang
python scripts/make-raylib-stub.py
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$PWD/build/zig-cc.exe"
export GIZLET_RAYLIB_LIB="$PWD/build/gizlet-lib"
bash scripts/package.sh
```

The driver expands the linker response file rustc writes and injects `-target aarch64-linux-gnu`; on Linux cc-rs supplies both to the sh wrapper. `make-raylib-stub.py` covers the other host-only piece: runtime 1's `libraylib.so.600` lives on the card or in a Bazel build, so the script emits an empty shared object that carries that SONAME. It is never shipped and never called — the device resolves the real library at launch.

### Install without a network

A Gizlet OS card carries `card-install` in its boot partition's `features`, which means the data partition can be written from the desktop. Pull the card, put it in a card reader, and:

```sh
python scripts/card-install.py --disk 2 --list   # list partitions first
python scripts/card-install.py --disk 2          # then install
```

It unmounts the FAT boot volume, takes partition 3's offset, and drives [gizlet-card](https://github.com/gizlet/card-tool) through `check`, `install` and `close` — the same libext2fs path the desktop Launcher uses. Put the card back and the handheld's own startup service finishes the install. `GIZLET_CARD` points at the binary if it is not in `../tools/`.

On Windows without a C toolchain, the local recipe used on this machine: `raylib-sys` is built with
`nobindgen` here, so there is no libclang step at all — the FFI binding is read from
`vendor/raylib_bindings.rs`.  What is still needed is a C compiler for raylib itself (cc-rs plus
CMake) and an archiver.  With no MinGW present, the `ziglang` wheel supplies one; `build/zcc.c` is a
gcc-shaped driver that forwards to `zig cc`, rewrites the target triple (`x86_64-pc-windows-gnu` ->
`x86_64-windows-gnu`, which Zig rejects otherwise) and drops the MSVC-only flags cc-rs passes:

```sh
python -m pip install ziglang
cc -O2 -o build/zcc.exe build/zcc.c
cp build/zcc.exe build/gcc.exe; cp build/zcc.exe build/g++.exe
cp build/zcc.exe build/zcc-ar.exe; cp build/zcc.exe build/zcc-ranlib.exe
python -m ziglang cc -c build/stat-shim.c -o build/stat-shim.o

export CC="$PWD/build/gcc.exe" CXX="$PWD/build/g++.exe" \
       CC_x86_64_pc_windows_gnu="$PWD/build/gcc.exe" \
       CXX_x86_64_pc_windows_gnu="$PWD/build/g++.exe" \
       AR_x86_64_pc_windows_gnu="$PWD/build/zcc-ar.exe" \
       CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$PWD/build/gcc.exe"
export CMAKE_GENERATOR=Ninja CARGO_INCREMENTAL=0
cargo +stable-x86_64-pc-windows-gnu build --release --offline
```

`build/stat-shim.c` exists because Zig's mingw-w64 headers map `stat()` to `stat64i32`, a UCRT
symbol the Rust linker's msvcrt import library does not carry.  The game embeds every asset with
`include_bytes!` and never calls raylib's file functions, so the stub is a safe empty implementation;
`build.rs` links it only when the target is `windows` + `gnu`, which keeps CI, macOS and the
handheld out of it.  Both files are host-side scaffolding and are not part of any package.

## Commands

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Run the desktop prototype with a 640x480 viewport and keyboard or controller. |
| `./scripts/dev.sh build` | Build the local executable with the committed lockfile. |
| `./scripts/dev.sh test` | Run automated tests without a handheld. |
| `./scripts/dev.sh package [TARGET...]` | Build `.gzl` packages into `dist/`; with no target, build the Gizlet OS package. |
| `./scripts/dev.sh run -- --bench [frames]` | Unlock the fps cap and print a two-pass frame budget. |

## Controls

Gizlet buttons are read through `gizlet-device-input`, which applies the player's mapping and `GIZLET_SWAP_AB`.

| Gizlet button | Action | Default desktop key |
| --- | --- | --- |
| D-pad / left stick | Move and aim (the stick is analogue, so a half push walks at half pace); Up/Down picks a row in a panel or the shop | Arrow keys / WASD |
| Left/Right | Walk freely along the 1280 px camp (continuous, the camera follows); swap character, adjust a setting; pick a card | Q / E |
| A | Jump; confirm in menus; open a stall when standing at its counter | Space, Enter, K |
| R1 | Take the gun underfoot, or enter an open gate / shaft | E |
| B | Fire the equipped weapon; leave the shop | Backspace, J |
| Down + B | Slide dash | Down + Backspace |
| X | EMP burst: clears nearby bullets and chips nearby enemies | I |
| Start (ST) | Pause; close a panel; leave the shelter for the title | P |
| — | 设置 → 显示方式 switches 窗口 / 全屏, remembered in the save | F11 |

## Displays

The game only knows one coordinate system: 640x480. `src/view.rs` puts it on whatever window the
player has, by rendering the frame into a 640x480 render texture and blitting it back with a
point filter:

- **Window size at launch** — the largest whole multiple of 640x480 that fits the monitor minus
  96 px of chrome, at least 1x.  A 1080p screen opens 1280x960, a 4K screen 2560x1920.
- **Scaling rule** — whole multiples whenever the window can hold 2x or more, because the art is
  1 px wide in places (scanlines, vignette, glyph strokes) and a 2.25x nearest-neighbour blit makes
  those lines appear and disappear row by row.  Below 2x there is nothing left to give up, so a
  fractional fit fills the window instead of shrinking the picture into a corner.
- **Letterbox** — the leftover space is filled with the darker background colour, so a 16:9 monitor
  gets two side bars and a 4:3 monitor fills exactly.
- **Resizing and fullscreen** — the window is created resizable; every frame compares the window
  size and recomputes the destination rectangle, so dragging the edge or pressing F11 works mid-run
  and the setting is saved.
- **The 640x480 case is free** — when the screen is exactly the canvas, `begin`/`end` return
  immediately and the frame goes straight to the back buffer.  No render texture is allocated at
  all: the off-screen target is created lazily on the first frame that actually needs scaling.
- **One handheld package, two handheld screens** — on `gizlet-os` the window is opened with
  `InitWindow(0, 0, ...)`, so the display picks its own size.  The R36S reports 640x480 and takes
  the free direct path; the R36MAX2 reports 1024x768 and gets the same 640x480 canvas scaled 1.6x
  to fill it.  Both are 4:3, so neither gets a border.  Runtime 1's raylib is left with one less
  off-screen target on the R36S, and settings still drops the 显示方式 row on handheld: there is
  no window to switch there.

## Performance

`--bench [frames]` runs the same maxed-out fight twice (Storm at max 增幅, sixteen bodies held
alive as a stress ceiling above the ten-per-wave layout, trigger held) and prints the frame budget:

1. **locked rates** — 60 / 120 / 144 / 240 Hz for 1.5 s each, with avg / p99 / worst frame,
   so you can see whether the display gets fed.
2. **unlocked pass** — times `update()` alone, then the whole drawn frame; the difference is
   the render cost.

Reference run — Ryzen 5 5600, Radeon RX 6750 GRE 10 GB, Windows 10, 640x480 window:

| pass | result |
| --- | --- |
| 60 Hz locked | 60.1 fps, p99 17.7 ms, worst 17.7 ms, no missed frames |
| 120 Hz locked | 119.2 fps, p99 9.1 ms, worst 9.1 ms |
| 144 Hz locked | 144.5 fps, p99 7.2 ms, worst 7.4 ms |
| 240 Hz locked | 247.1 fps, p99 5.1 ms, worst 5.2 ms |
| unlocked, combat | 3.10 ms average frame (3.03 ms median, p95 3.56 ms) → ~322 fps |
| unlocked, shelter | 0.46 ms → ~2 165 fps |
| logic only | 55 us per update in the stress fight, 0.3% of a 60 Hz frame |

Run to run the combat frame moves by a few hundred microseconds on this machine (earlier runs of the
same build measured 3.29 ms and 3.01 ms), so read the numbers as a band, not a value.

Rendering is nearly the whole cost.  A frame at this load is about 1 500 draw submissions — 200
projectiles at six to eight primitives each, 460 particles, the HUD glyphs and the weather — and
each `Draw*` call costs roughly 2 us in raylib's batched path, so the frame is CPU-bound on
submission rather than GPU-bound.  Three things carry the cost today:

- **The screen-space overlays are baked.**  Scanlines are 120 one-pixel rectangles across the
  frame; they never move, so `bake_scanlines` renders them into one texture at boot.  That alone
  was 0.8 ms of the combat frame.
- **Bullets are culled to the camera.**  The room is 1280 px wide and the viewport 640, so about
  half of a long fight's projectiles are off-screen; each one still cost six or seven calls.
- **Glyphs are looked up, not scanned.**  `UiFont` used to run `position()` over the 1 300-entry
  character table once per character drawn; it now keeps a 64K code-point table, which is what the
  HUD's few hundred glyphs per frame ask for.

What is *not* here yet: merging the whole frame into one vertex stream.  A `rlBegin(RL_TRIANGLES)`
passthrough was written and measured, and it never reached the screen on this driver — the same
batch, shader and matrix drew raylib's own `DrawRectangle` but not hand-written triangles — so the
merging was dropped rather than shipped blind.  `src/paint.rs` keeps the seam: every module draws
through it, so a second attempt only has to change that one file.

The cap starts at 60 Hz in `main.rs` (`SetTargetFPS(60)`) and the 设置 terminal can move it to
120 / 144 / 240; the host applies a saved value on the next frame.

## Key files

- `gizlet.toml` — Store metadata and package declarations.
- `src/main.rs` — Application entry, render loop, input and the shared draw helpers.
- `src/view.rs` — Display adaptation: the 640x480 render texture, whole-multiple scaling, letterbox,
  window sizing and the 窗口 / 全屏 switch.  The render texture is allocated on demand: a 640x480
  screen draws straight to the back buffer (R36S), a larger one scales the canvas up (R36MAX2,
  desktop).  The placement maths is unit tested.
- `src/pets.rs` — Pet eggs and companions: the six kinds, hatch odds, level/XP thresholds, follower
  positions and boon-family synergy.  Pure data and logic so the whole loop is unit tested;
  `game.rs` wires the effects into combat and `sprites.rs` draws them.
- `src/paint.rs` — The one seam every 2D primitive is drawn through.  Currently a pass-through to
  `raylib_sys::Draw*`; it exists so a batching attempt only has to change one file.
- `src/screens.rs` — Boot cut-scene, title screen, shelter hub and the six terminal panels.
- `src/game.rs` — Pure game state and rules, with unit tests.  The room generator lives here too:
  `Layout` (the nine skeletons) crossed with the eight themes gives `ROOM_COUNT` rooms; each theme
  names its own two-monster cast and its gun pool, and `roll_drop` / `roll_weapon_drop` hand
  everything out from corpses.
- `src/save.rs` — Versioned save load/store.
- `src/sprites.rs` — Embedded sprite textures and the sliced-frame draw helpers.
- `src/backgrounds.rs` — Painted room backdrops and their procedural weather layers.
- `src/loadout.rs` — Gun rolls: rarity, the eleven affixes, the numbers `fire_weapon` reads,
  and the seeded generator that decides what a body leaves behind.
- `src/elements.rs` — The three elemental loads, the eight districts' weakness/ward table, and
  the burn / chill / freeze clocks.  Pure maths, no drawing.
- `src/talents.rs` — The generated 天赋 board: five branches x forty layers x five candidates,
  a thousand nodes from one integer hash, and the save-side picks that reconstruct it.
- `src/audio.rs` — The whole sound layer, synthesised at boot: twenty-two effects (three voices
  each), three four-bar music loops from one sequencer — 148 BPM drive, 172 BPM boss, 96 BPM hub —
  and a no-device silent fallback.
- `src/bullets.rs` — The projectile renderer: one silhouette per weapon.
- `src/palette.rs` — The colours the whole game draws with.
- `src/platforms.rs` — Room materials, platform shapes and the ground drawn under each room.
- `src/portals.rs` — The eight exit formats, one per theme, plus the shaft used by the middle doors.
- `src/boss_frames.rs` — Generated boss sheet geometry.
- `src/anim.rs` — Pose tracks: per-frame whole-pixel offsets for the torso, head and legs.
- `src/ui.rs` + `src/ui_atlas.rs` — Glyph atlas renderer and generated character table.
- `assets/sprites/`, `assets/fonts/` — Embedded sprites and the Unifont-derived atlas.
- `scripts/build_sprites.py` — Regenerates `assets/sprites/*.png` from the concept sheets.
- `scripts/build_backgrounds.py` — Regenerates `assets/backgrounds/*.png` from the painted sheets.
- `scripts/gen_vendors.py` — Draws the six shelter vendors (idle + greeting) on the cast's rig and
  regenerates `src/vendor_frames.rs`.
- `scripts/gen_font_atlas.py` — Regenerates the glyph atlas from `scripts/` sources and Unifont.
- `scripts/dev.sh` — Common command entry point.
- `scripts/package.sh` — Gizlet OS package assembly.
- `scripts/pack.py` — `.gzl` writer with manifest and checksums.
- `store/` — Store art and about pages.  `store/cover.png` is composed by
  `store/compose_cover.py` from a real `--capture combat` frame at its native 1280x960, so the cover
  is the game rather than a drawing of it; `store/generate_icon.py` draws the icon.  The PNGs are
  mirrored as base64 in `store/art-sources/`, which is what CI decodes, so both copies move together.
- `ASSETS.md` — Asset provenance.

## Platforms

Gizlet OS is the only published target. One package ships from CI: the handheld `lite` build on `ubuntu-24.04-arm`. Nothing else is declared in `gizlet.toml`, because the Store treats a declared-but-missing package as a fatal error — `...aarch64-apple-darwin-full.gzl is missing from the GitHub release` rejected a whole release on 2026-12-09 — so a platform that is not being published must not be declared either.

Windows and macOS were published up to 0.10.0. They are not any more: the two macOS packages had already been dropped for 0.10.0 because five release attempts in a row sat in the macOS queue for fifteen minutes and were cancelled with `runner_name` still empty, and Windows followed on request. The desktop builds themselves are unchanged and still compile — `cargo build --release` on this machine produces the Windows binary, and the `windows` + `gnu` link shim is still in `build.rs`; only the packaged, Store-published artifacts are gone. The exact `[[packages]]` blocks and the two CI jobs that built them are in `git show v0.10.0:gizlet.toml` and `git show v0.10.0:.github/workflows/store-ci.yml`, so bringing a platform back is a paste, not a rewrite.

The Windows and macOS jobs remain in the workflow as test-only jobs (macOS with `continue-on-error`, out of the release's `needs`): a queue that never drains must not be able to hold the release, and cross-platform `cargo test` still catches a regression the handheld alone would not.

No web package is declared. The Gizlet OS build links `raylib-sys` against the runtime's stub library and reads the pad through `device-input`, and this tree has no Emscripten build of raylib or of the browser input bridge yet, so there is nothing that runs under `wasm32-unknown-emscripten` today; `Play online` is therefore unavailable and the Store links straight to the installable packages.

## License and assets

Code is MIT licensed. The sprites and the room backdrops come from the project owner's own concept
sheets, and the glyph atlas from GNU Unifont (OFL 1.1). See `ASSETS.md`.
