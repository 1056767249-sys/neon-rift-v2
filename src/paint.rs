//! 所有二维图元的一个中转层。
//!
//! 这一层最早是为了把整个游戏的图元合并成一条顶点流（`rlBegin(RL_TRIANGLES)`
//! 手写顶点）而建的：raylib 每个 `Draw*` 都自带一次 `rlBegin`/`rlEnd`，一帧
//! 两千多个图元，光提交开销就比整个逻辑步还贵。
//!
//! 但那条路在这台机器上走不通。手写顶点流能进 rlgl 的批，却始终不落到屏幕
//! 上——同一帧里 `DrawRectangle` 的矩形看得见，`DrawTriangle` 的三角形看不见，
//! 两种原语在同一批、同一着色器、同一矩阵下结果不同。查过 `rlBegin` 的 draw
//! 对齐、`rlSetTexture` 的切批时机、`rlCheckRenderBatchLimit` 的溢出分支，
//! 都没能解释这个差别，所以合并顶点流这条路先放下：画不出来的帧率没有意义。
//!
//! 保留下来的价值是这层壳本身。所有模块都通过这里的别名调用（`use crate::
//! paint::{circle as DrawCircle, ...}`），将来若要把批处理再做一次，只改这个
//! 文件，三十个调用点一个字都不用动。眼下每个函数就是一次转发，语义与
//! `raylib_sys::Draw*` 完全一致。
//!
//! 一条纪律：`flush()` 必须在 `BeginMode2D`/`EndMode2D`、截图之类会切换矩阵或
//! 帧缓冲的地方之前调用。现在它是空操作（raylib 自己会在这些地方提交批），
//! 但调用点保留着，重做批处理时不用回头找位置。

use raylib_sys::{
    Color, DrawCircle, DrawCircleLines, DrawCircleV, DrawEllipse, DrawEllipseLines,
    DrawLine, DrawLineEx, DrawPoly, DrawRectangle, DrawRectangleGradientEx,
    DrawRectangleGradientH, DrawRectangleGradientV, DrawRectangleLines, DrawRectangleRec,
    DrawRing, DrawTexturePro, DrawTriangle, Rectangle, Texture2D, Vector2,
};
use std::ffi::c_int;

pub unsafe fn rectangle(pos_x: c_int, pos_y: c_int, width: c_int, height: c_int, color: Color) {
    DrawRectangle(pos_x, pos_y, width, height, color);
}

/// 游戏大量用浮点坐标，这里省掉调用点的四次 `as i32`。
pub unsafe fn rect_f(x: f32, y: f32, w: f32, h: f32, color: Color) {
    DrawRectangleRec(
        Rectangle {
            x,
            y,
            width: w,
            height: h,
        },
        color,
    );
}

pub unsafe fn rectangle_lines(
    pos_x: c_int,
    pos_y: c_int,
    width: c_int,
    height: c_int,
    color: Color,
) {
    DrawRectangleLines(pos_x, pos_y, width, height, color);
}

pub unsafe fn rectangle_gradient_v(
    pos_x: c_int,
    pos_y: c_int,
    width: c_int,
    height: c_int,
    top: Color,
    bottom: Color,
) {
    DrawRectangleGradientV(pos_x, pos_y, width, height, top, bottom);
}

pub unsafe fn rectangle_gradient_h(
    pos_x: c_int,
    pos_y: c_int,
    width: c_int,
    height: c_int,
    left: Color,
    right: Color,
) {
    DrawRectangleGradientH(pos_x, pos_y, width, height, left, right);
}

pub unsafe fn rectangle_gradient_ex(
    rec: Rectangle,
    top_left: Color,
    bottom_left: Color,
    bottom_right: Color,
    top_right: Color,
) {
    DrawRectangleGradientEx(rec, top_left, bottom_left, bottom_right, top_right);
}

pub unsafe fn circle(center_x: c_int, center_y: c_int, radius: f32, color: Color) {
    DrawCircle(center_x, center_y, radius, color);
}

pub unsafe fn circle_f(cx: f32, cy: f32, radius: f32, color: Color) {
    DrawCircleV(Vector2 { x: cx, y: cy }, radius, color);
}

pub unsafe fn circle_lines(center_x: c_int, center_y: c_int, radius: f32, color: Color) {
    DrawCircleLines(center_x, center_y, radius, color);
}

pub unsafe fn ellipse(center_x: c_int, center_y: c_int, radius_h: f32, radius_v: f32, color: Color) {
    DrawEllipse(center_x, center_y, radius_h, radius_v, color);
}

pub unsafe fn ellipse_lines(
    center_x: c_int,
    center_y: c_int,
    radius_h: f32,
    radius_v: f32,
    color: Color,
) {
    DrawEllipseLines(center_x, center_y, radius_h, radius_v, color);
}

pub unsafe fn ring(
    center: Vector2,
    inner_radius: f32,
    outer_radius: f32,
    start_angle: f32,
    end_angle: f32,
    segments: c_int,
    color: Color,
) {
    DrawRing(
        center,
        inner_radius,
        outer_radius,
        start_angle,
        end_angle,
        segments,
        color,
    );
}

pub unsafe fn line(start_x: c_int, start_y: c_int, end_x: c_int, end_y: c_int, color: Color) {
    DrawLine(start_x, start_y, end_x, end_y, color);
}

pub unsafe fn line_ex(start: Vector2, end: Vector2, thick: f32, color: Color) {
    DrawLineEx(start, end, thick, color);
}

pub unsafe fn triangle(v1: Vector2, v2: Vector2, v3: Vector2, color: Color) {
    DrawTriangle(v1, v2, v3, color);
}

pub unsafe fn poly(center: Vector2, sides: c_int, radius: f32, rotation: f32, color: Color) {
    DrawPoly(center, sides, radius, rotation, color);
}

pub unsafe fn texture_pro(
    texture: Texture2D,
    source: Rectangle,
    dest: Rectangle,
    origin: Vector2,
    rotation: f32,
    tint: Color,
) {
    DrawTexturePro(texture, source, dest, origin, rotation, tint);
}

/// 把已经排队的图元交给 GPU。现在是空操作：raylib 自己在换矩阵、换帧缓冲和
/// `EndDrawing` 时提交，顺序天然是对的。
pub unsafe fn flush() {}
