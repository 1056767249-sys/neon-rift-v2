//! 全游戏共用的"面板语言"。
//!
//! HUD 方块、选择卡、结算表、聚集地面板外壳都从这里出图，所以切角、
//! 双段顶线、描边亮度只写一份：改一次，所有界面一起跟着变。
//!
//! 所有图元都是用矩形和直线拼的，不用多边形填充 —— 在 640×480 上，
//! 多边形的顶点绕序和边缘抗锯齿会让 1 px 描边出现缺角，而矩形叠出来
//! 的斜边永远是干净的。

use crate::palette::{tint, GRID, MUTED, PANEL, TEXT, YELLOW};
use crate::{fill_rect, line, outline_rect, text, text_centered, text_width};
use raylib_sys::Color;

/// 右上角斜切的长度，全 UI 统一。整数像素：斜边靠逐行矩形拼出来。
pub const CUT: f32 = 8.0;

/// 一块实心板：矩形 + 右上切角。
pub unsafe fn slab(x: f32, y: f32, w: f32, h: f32, color: Color) {
    let cut = CUT.min(h).min(w * 0.5);
    let mut i = 0.0;
    while i < cut {
        fill_rect(x, y + i, w - (cut - i), 1.0, color);
        i += 1.0;
    }
    if h > cut {
        fill_rect(x, y + cut, w, h - cut, color);
    }
}

/// 同形状的 1 px 描边。
pub unsafe fn outline_slab(x: f32, y: f32, w: f32, h: f32, color: Color) {
    let cut = CUT.min(h).min(w * 0.5);
    fill_rect(x, y, w - cut, 1.0, color);
    line(x + w - cut, y, x + w - 1.0, y + cut - 1.0, color);
    fill_rect(x + w - 1.0, y + cut, 1.0, h - cut, color);
    fill_rect(x, y + h - 1.0, w, 1.0, color);
    fill_rect(x, y + 1.0, 1.0, h - 1.0, color);
}

/// 顶部亮线：强者在前、残段在后，像一条被截断的进度。
pub unsafe fn top_rule(x: f32, y: f32, w: f32, accent: Color) {
    let span = (w - CUT).max(0.0);
    let head = span * 0.34;
    fill_rect(x, y, head, 2.0, accent);
    fill_rect(x + head, y, span - head, 2.0, tint(accent, 96));
}

/// HUD 方块 / 面板：实心底、切角、亮顶、左侧脊柱。
pub unsafe fn plate(x: f32, y: f32, w: f32, h: f32, accent: Color, alpha: u8) {
    slab(x, y, w, h, tint(PANEL, alpha));
    outline_slab(x, y, w, h, tint(accent, 84));
    top_rule(x, y, w, accent);
    fill_rect(x, y + 2.0, 2.0, h - 4.0, tint(accent, 70));
}

/// 一张可选的卡。选中态靠三层描边往外发光，而不是靠底色变亮 ——
/// 在深色场景上，一层亮边比一整块亮底更容易被眼睛抓住。
pub unsafe fn card(x: f32, y: f32, w: f32, h: f32, accent: Color, selected: bool) {
    if selected {
        outline_slab(x - 3.0, y - 3.0, w + 6.0, h + 6.0, tint(accent, 32));
        outline_slab(x - 1.0, y - 1.0, w + 2.0, h + 2.0, tint(accent, 116));
        slab(x, y, w, h, tint(PANEL, 255));
        outline_slab(x, y, w, h, accent);
        fill_rect(x, y, w - CUT, 3.0, accent);
        fill_rect(x, y + h - 3.0, w, 3.0, tint(accent, 70));
    } else {
        slab(x, y, w, h, tint(PANEL, 238));
        outline_slab(x, y, w, h, tint(GRID, 235));
        fill_rect(x, y, w - CUT, 3.0, tint(accent, 86));
    }
}

/// 一行可点的按钮。热态用 accent 底色 + 顶部亮条，冷态退回面板灰。
pub unsafe fn button(x: f32, y: f32, w: f32, h: f32, accent: Color, label: &str, hot: bool) {
    if hot {
        slab(x, y, w, h, tint(accent, 30));
        outline_slab(x, y, w, h, tint(accent, 225));
        fill_rect(x, y, w - CUT, 2.0, accent);
        fill_rect(x, y + h - 2.0, w, 2.0, tint(accent, 70));
    } else {
        slab(x, y, w, h, tint(PANEL, 236));
        outline_slab(x, y, w, h, tint(GRID, 226));
        fill_rect(x, y, w - CUT, 2.0, tint(accent, 82));
    }
    let color = if hot { YELLOW } else { tint(TEXT, 205) };
    text_centered(label, x + w * 0.5, (y + (h - 12.0) * 0.5) as i32, 12, color);
}

/// 细进度条：填充段顶部带一条高光，看起来像有厚度的液体而不是色块。
pub unsafe fn meter(x: f32, y: f32, w: f32, h: f32, frac: f32, color: Color, back: Color) {
    fill_rect(x, y, w, h, back);
    let f = frac.clamp(0.0, 1.0);
    if f <= 0.0 {
        return;
    }
    fill_rect(x, y, w * f, h, color);
    if h >= 3.0 {
        fill_rect(x, y, w * f, (h * 0.34).max(1.0), tint(TEXT, 64));
    }
}

/// 键帽 + 动作，例如 `[X] 释放`。返回整块占用的宽度，方便横向排版。
pub unsafe fn key_hint(x: f32, y: f32, key: &str, label: &str, size: i32, color: Color) -> f32 {
    let kw = text_width(key, size) + 10.0;
    // 14 px 的 HUD 字和 16 px 的菜单字都装得进 17 px 的键帽。
    let box_h = 17.0;
    fill_rect(x, y - 3.0, kw, box_h, tint(color, 30));
    fill_rect(x, y - 3.0, kw, 1.0, tint(color, 110));
    outline_rect(x, y - 3.0, kw, box_h, tint(color, 130));
    text_centered(key, x + kw * 0.5, y as i32, size, color);
    let lx = x + kw + 7.0;
    text(label, lx as i32, y as i32, size, tint(MUTED, 232));
    lx + text_width(label, size) - x
}

/// 覆盖层面板的标题区：大标题、一句副标题、一条贯穿细线。
pub unsafe fn masthead(x: f32, y: f32, w: f32, title: &str, sub: &str, accent: Color) {
    text_centered(title, x + w * 0.5, y as i32, 24, accent);
    text_centered(sub, x + w * 0.5, (y + 40.0) as i32, 12, tint(MUTED, 215));
    fill_rect(x + 24.0, y + 62.0, w - 48.0, 1.0, tint(accent, 60));
    fill_rect(x + 24.0, y + 62.0, 88.0, 1.0, tint(accent, 200));
}

/// 表格行：左标签、右数值、底下一根几乎看不见的线。
pub unsafe fn stat_row(x: f32, y: f32, w: f32, label: &str, value: &str, color: Color) {
    text(label, x as i32, y as i32, 12, tint(MUTED, 225));
    text_right(value, x + w, y, 12, color);
    fill_rect(x, y + 17.0, w, 1.0, tint(GRID, 150));
}

/// 右对齐到 `right` 的文本。
pub unsafe fn text_right(value: &str, right: f32, y: f32, size: i32, color: Color) {
    let w = text_width(value, size);
    text(value, (right - w) as i32, y as i32, size, color);
}

/// 屏幕中央一条提示带：出口开启、拾取播报这类"当前该做什么"。
pub unsafe fn banner(center_x: f32, y: f32, label: &str, accent: Color) {
    let w = text_width(label, 12) + 28.0;
    let x = center_x - w * 0.5;
    slab(x, y, w, 22.0, tint(PANEL, 240));
    outline_slab(x, y, w, 22.0, tint(accent, 190));
    fill_rect(x, y, w - CUT, 2.0, accent);
    text_centered(label, center_x, (y + 6.0) as i32, 12, accent);
}
