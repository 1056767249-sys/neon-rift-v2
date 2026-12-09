//! 屏幕适配：游戏只认识 640×480 这一个坐标系，这一层负责把它放进任意
//! 尺寸的窗口。
//!
//! 渲染先落在 640×480 的渲染纹理上，再等比放大贴到窗口中间，多出来的
//! 一圈用暗底压住（letterbox）——16:9 的显示器是左右两条边，4:3 的老显
//! 示器正好铺满，掌机屏则是一倍原样。
//!
//! 为什么先试整数倍：整套美术是 1 像素画出来的，扫描线、暗角、点阵字的
//! 笔画都只有 1 px 宽。2.25 倍的非整数放大配上 NEAREST，这些线会一行有
//! 一行没有，玩家说不出哪里不对，但会觉得脏。所以窗口够大到能放 2 倍以
//! 上时一律取整；窗口比 2 倍还小时没有可退的余地，让分数倍接手，至少把
//! 画面撑满。
//!
//! 窗口本身就是 640×480（掌机、或玩家把窗口拖回原尺寸）时不再过一道纹
//! 理：`direct` 让 begin/end 变成空操作，省掉一整屏的贴图和清屏。
//!
//! 掌机构建下（`gizlet-os`）整层是死的：R36S 的屏固定 640×480，没有窗口
//! 可缩放，也就没有要适配的东西。而那里的 raylib 只保证最基本的 GL 路径，
//! 多一个离屏纹理就多一分黑屏的可能，所以宁可留着代码不用。

use crate::game::{SCREEN_H, SCREEN_W};
use crate::palette::{BG, DARK};
use raylib_sys::Color;
use raylib_sys::{
    BeginTextureMode, ClearBackground, ClearWindowState, ConfigFlags, DrawTexturePro,
    EndTextureMode, GetCurrentMonitor, GetMonitorHeight, GetMonitorPosition, GetMonitorWidth,
    GetScreenHeight, GetScreenWidth, IsWindowResized, LoadRenderTexture, Rectangle,
    RenderTexture2D, SetTextureFilter, SetWindowSize, SetWindowState, TextureFilter,
    UnloadRenderTexture, Vector2,
};
use std::ffi::{c_int, c_uint};

pub struct View {
    target: RenderTexture2D,
    /// 上一次算出来的落点，只在窗口尺寸真的变了时重算。
    dest: Rectangle,
    screen: (c_int, c_int),
    direct: bool,
}

/// 窗口留白：给标题栏、边框和任务栏留 96 px。
///
/// 原来按屏幕高度乘一个百分比留边，1080p 上算出来 885 px，正好差 75 px
/// 放不下 2 倍（960），于是窗口只剩一倍——1440 的屏开着 640×480 的窗口，
/// 这是最不想要的结果。固定让 96 px 比按比例算更接近真实占用。
const WINDOW_CHROME: c_int = 96;

/// 掌机上没有第二个窗口尺寸可选，这一层整个不参与。`main` 也用它决定
/// 要不要开可缩放窗口。
pub const HANDHELD: bool = cfg!(feature = "gizlet-os");

impl View {
    /// 只创建渲染纹理，不改窗口。`size_window` 为假时窗口保持 640×480，
    /// 截图与基准测试要的是可复现的原始像素。
    pub unsafe fn new(size_window: bool) -> Self {
        // 掌机不分配离屏纹理：`begin`/`end` 什么都不做，`target` 不会被用到，
        // 而多一个 FBO 只会在只有基础 GL 的设备上多一个失败点。
        let target = if HANDHELD {
            std::mem::zeroed()
        } else {
            let target = LoadRenderTexture(SCREEN_W, SCREEN_H);
            SetTextureFilter(target.texture, TextureFilter::TEXTURE_FILTER_POINT as c_int);
            target
        };
        let mut view = Self {
            target,
            dest: Rectangle {
                x: 0.0,
                y: 0.0,
                width: SCREEN_W as f32,
                height: SCREEN_H as f32,
            },
            screen: (SCREEN_W, SCREEN_H),
            direct: true,
        };
        if size_window && !HANDHELD {
            view.apply(false);
        }
        view
    }

    /// 切到窗口或全屏。全屏走无边框铺满（`FLAG_FULLSCREEN_MODE`）而不是
    /// 改显示器分辨率：换模式会让画面重新同步一次黑屏，而 640×480 的
    /// 内容本来就要缩放，改分辨率一点好处也没有。
    pub unsafe fn apply(&mut self, fullscreen: bool) {
        if HANDHELD {
            return;
        }
        let flag = ConfigFlags::FLAG_FULLSCREEN_MODE as c_uint;
        if fullscreen {
            SetWindowState(flag);
            return;
        }
        ClearWindowState(flag);
        let (w, h) = fit_window(SCREEN_W, SCREEN_H);
        SetWindowSize(w, h);
        let monitor = GetCurrentMonitor();
        let at = GetMonitorPosition(monitor);
        let (mw, mh) = (GetMonitorWidth(monitor), GetMonitorHeight(monitor));
        // 摆到显示器中央，而不是让窗口从桌面左上角长出来。
        raylib_sys::SetWindowPosition(
            at.x as c_int + (mw - w) / 2,
            at.y as c_int + (mh - h) / 2,
        );
    }

    /// 每一帧开头调用，已处在 `BeginDrawing()` 之内。
    pub unsafe fn begin(&mut self) {
        if HANDHELD {
            return;
        }
        let size = (GetScreenWidth(), GetScreenHeight());
        if size != self.screen || IsWindowResized() {
            self.screen = size;
            self.dest = place(size.0, size.1);
        }
        // 窗口刚好就是虚拟分辨率时，这一层什么都不用做。
        self.direct = size.0 == SCREEN_W && size.1 == SCREEN_H;
        if self.direct {
            return;
        }
        BeginTextureMode(self.target);
        ClearBackground(BG);
    }

    /// 每一帧结尾调用，仍在 `BeginDrawing()` 之内、`EndDrawing()` 之前。
    pub unsafe fn end(&mut self) {
        if self.direct || HANDHELD {
            return;
        }
        EndTextureMode();
        // 边条：比游戏本体的背景再深一档，让"画面边界"看得出来。
        ClearBackground(DARK);
        DrawTexturePro(
            self.target.texture,
            Rectangle {
                x: 0.0,
                y: 0.0,
                // 渲染纹理在 OpenGL 里是上下翻的，源矩形给负高度翻回来。
                width: SCREEN_W as f32,
                height: -(SCREEN_H as f32),
            },
            self.dest,
            Vector2 { x: 0.0, y: 0.0 },
            0.0,
            Color::WHITE,
        );
    }

    pub unsafe fn unload(&self) {
        if HANDHELD {
            return;
        }
        UnloadRenderTexture(self.target);
    }
}

/// 窗口模式下的首选尺寸：能塞下的最大整数倍，至少一倍。
unsafe fn fit_window(vw: c_int, vh: c_int) -> (c_int, c_int) {
    let monitor = GetCurrentMonitor();
    let max_w = GetMonitorWidth(monitor) - WINDOW_CHROME;
    let max_h = GetMonitorHeight(monitor) - WINDOW_CHROME;
    let scale = (max_w / vw).min(max_h / vh).max(1);
    // 屏幕比虚拟分辨率还小的极端情况：一倍都会溢出，那就让它溢出，
    // 玩家自己拖窗口比看一个裁掉边的画面好。
    (
        (vw * scale).min(max_w.max(vw)),
        (vh * scale).min(max_h.max(vh)),
    )
}

/// 画布在窗口里的落点。
///
/// 2 倍是分水岭：够 2 倍就取整，像素线才齐；不够 2 倍时取整会把画面缩成
/// 一小块，不如分数倍铺满。
fn place(w: c_int, h: c_int) -> Rectangle {
    let vw = SCREEN_W as f32;
    let vh = SCREEN_H as f32;
    let fit = (w as f32 / vw).min(h as f32 / vh);
    let scale = if fit >= 2.0 { fit.floor() } else { fit.max(0.05) };
    let dw = (vw * scale).round();
    let dh = (vh * scale).round();
    Rectangle {
        x: ((w as f32 - dw) * 0.5).round(),
        y: ((h as f32 - dh) * 0.5).round(),
        width: dw,
        height: dh,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_window_matches_the_canvas() {
        let dest = place(SCREEN_W, SCREEN_H);
        assert_eq!(dest.width, SCREEN_W as f32);
        assert_eq!(dest.height, SCREEN_H as f32);
        assert_eq!(dest.x, 0.0);
        assert_eq!(dest.y, 0.0);
    }

    #[test]
    fn big_windows_snap_to_a_whole_multiple() {
        // 1080p：2.25 倍会被拉回 2 倍，剩下的压在左右两条边里。
        let dest = place(1920, 1080);
        assert_eq!(dest.width, 1280.0);
        assert_eq!(dest.height, 960.0);
        // 左右居中，上下各留 60 px。
        assert_eq!(dest.x, 320.0);
        assert_eq!(dest.y, 60.0);
    }

    #[test]
    fn exact_multiples_leave_no_border() {
        let dest = place(1920, 1440);
        assert_eq!(dest.width, 1920.0);
        assert_eq!(dest.height, 1440.0);
    }

    #[test]
    fn small_windows_fill_instead_of_shrinking() {
        // 1366×768 撑不满 2 倍，就让分数倍铺满高度：1.6 倍。
        let dest = place(1366, 768);
        assert_eq!(dest.height, 768.0);
        let scale = dest.width / SCREEN_W as f32;
        assert!((scale - 1.6).abs() < 0.01, "scale was {scale}");
        assert_eq!(dest.y, 0.0);
    }

    #[test]
    fn tiny_windows_still_draw_something() {
        let dest = place(100, 80);
        assert!(dest.width > 0.0 && dest.height > 0.0);
        assert!(dest.width <= 100.0);
    }
}
