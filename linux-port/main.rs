#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(dead_code, unused_imports)]

include!("bridge.rs");
include!("geo.rs");

mod hidhide;
#[cfg(target_os = "linux")]
mod hide_linux;
#[cfg(target_os = "linux")]
mod linux_tray;
mod home_view;
mod platform;
mod theme;
mod virtual_pad;

use gpui::{
    canvas, fill, point, prelude::*, px, quad, rgb, rgba, size, App, BorderStyle, Bounds,
    PathBuilder, Pixels, Point, TitlebarOptions, Window, WindowBounds, WindowOptions,
};
use home_view::HomeView;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::OnceLock;

const ACCENT: u32 = 0x4f8cff;
const ACCENT_HI: u32 = 0x7aa8ff;
const SHELL_EDGE: u32 = 0x45536e;
const SHELL_RIM_DIM: u32 = 0x262f42;

static APP_HWND: AtomicIsize = AtomicIsize::new(0);
#[cfg(windows)]
static MINIMIZE_HOOK: AtomicIsize = AtomicIsize::new(0);
pub(crate) static TRAY_READY: AtomicBool = AtomicBool::new(false);
pub(crate) static APP_VISIBLE: AtomicBool = AtomicBool::new(true);

#[cfg(windows)]
fn hide_native_window(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    if hwnd != 0 {
        APP_VISIBLE.store(false, Ordering::Release);
        unsafe {
            ShowWindow(hwnd as _, SW_HIDE);
        }
    }
}

#[cfg(windows)]
fn show_native_window(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    if hwnd != 0 {
        APP_VISIBLE.store(true, Ordering::Release);
        unsafe {
            ShowWindow(hwnd as _, SW_RESTORE);
            SetForegroundWindow(hwnd as _);
        }
    }
}

#[cfg(windows)]
unsafe extern "system" fn on_window_minimize(
    _hook: windows_sys::Win32::UI::Accessibility::HWINEVENTHOOK,
    event: u32,
    hwnd: windows_sys::Win32::Foundation::HWND,
    _object_id: i32,
    _child_id: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ShowWindow, EVENT_SYSTEM_MINIMIZESTART, SW_HIDE,
    };
    if event == EVENT_SYSTEM_MINIMIZESTART
        && hwnd as isize == APP_HWND.load(Ordering::Acquire)
        && TRAY_READY.load(Ordering::Acquire)
    {
        APP_VISIBLE.store(false, Ordering::Release);
        ShowWindow(hwnd, SW_HIDE);
    }
}

#[cfg(windows)]
fn install_minimize_to_tray_hook() {
    use windows_sys::Win32::UI::Accessibility::SetWinEventHook;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EVENT_SYSTEM_MINIMIZESTART, WINEVENT_OUTOFCONTEXT,
    };
    let hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_MINIMIZESTART,
            EVENT_SYSTEM_MINIMIZESTART,
            std::ptr::null_mut(),
            Some(on_window_minimize),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    MINIMIZE_HOOK.store(hook as isize, Ordering::Release);
}

#[cfg(windows)]
pub(crate) fn uninstall_minimize_to_tray_hook() {
    use windows_sys::Win32::UI::Accessibility::UnhookWinEvent;
    let hook = MINIMIZE_HOOK.swap(0, Ordering::AcqRel);
    if hook != 0 {
        unsafe {
            UnhookWinEvent(hook as _);
        }
    }
}

#[cfg(not(windows))]
fn install_minimize_to_tray_hook() {}
#[cfg(not(windows))]
pub(crate) fn uninstall_minimize_to_tray_hook() {}
#[cfg(target_os = "linux")]
fn hide_native_window(hwnd: isize) {
    APP_VISIBLE.store(false, Ordering::Release);
    platform::hide_x11_window(hwnd);
}
#[cfg(target_os = "linux")]
fn show_native_window(hwnd: isize) {
    APP_VISIBLE.store(true, Ordering::Release);
    platform::show_x11_window(hwnd);
}
#[cfg(not(any(windows, target_os = "linux")))]
fn hide_native_window(_: isize) {
    APP_VISIBLE.store(false, Ordering::Release);
}
#[cfg(not(any(windows, target_os = "linux")))]
fn show_native_window(_: isize) {
    APP_VISIBLE.store(true, Ordering::Release);
}

#[cfg(windows)]
static INSTANCE_MUTEX: AtomicIsize = AtomicIsize::new(0);

#[cfg(windows)]
fn ensure_single_instance() -> bool {
    use windows_sys::Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE},
    };
    let name: Vec<u16> = "Local\\PS4ToXbox.SingleInstance\0".encode_utf16().collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return true;
    }
    INSTANCE_MUTEX.store(handle as isize, Ordering::Release);
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let title: Vec<u16> = APP.encode_utf16().chain(std::iter::once(0)).collect();
        let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        if !hwnd.is_null() {
            unsafe {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
        return false;
    }
    true
}

#[cfg(target_os = "linux")]
fn ensure_single_instance() -> bool {
    platform::ensure_single_instance()
}
#[cfg(not(any(windows, target_os = "linux")))]
fn ensure_single_instance() -> bool {
    true
}

/// True when the window was shown from outside, e.g. by launching the app again.
pub(crate) fn shown_externally() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;
        let hwnd = APP_HWND.load(Ordering::Acquire);
        !APP_VISIBLE.load(Ordering::Acquire) && hwnd != 0 && unsafe { IsWindowVisible(hwnd as _) } != 0
    }
    #[cfg(target_os = "linux")]
    {
        platform::take_show_request()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        false
    }
}

pub(crate) fn hide_to_tray() {
    hide_native_window(APP_HWND.load(Ordering::Acquire));
}

pub(crate) fn show_from_tray() {
    show_native_window(APP_HWND.load(Ordering::Acquire));
}

fn controller_outline() -> &'static [(f32, f32)] {
    static BODY: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
    BODY.get_or_init(|| {
        let mut ctrl = R.to_vec();
        for &(x, y) in R[1..R.len() - 1].iter().rev() {
            ctrl.push((-x, y));
        }
        let n = ctrl.len();
        let mut body = Vec::with_capacity(n * 8);
        for i in 0..n {
            let [a, b, c, d] = [n - 1, 0, 1, 2].map(|o| ctrl[(i + o) % n]);
            for k in 0..8 {
                let t = k as f32 / 8.;
                let f = |a: f32, b: f32, c: f32, d: f32| {
                    0.5 * (2. * b
                        + (c - a) * t
                        + (2. * a - 5. * b + 4. * c - d) * t * t
                        + (3. * b - a - 3. * c + d) * t * t * t)
                };
                body.push((f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1)));
            }
        }
        body
    })
}

pub(crate) fn pack_rgba(c: [u8; 3], a: u8) -> u32 {
    u32::from_be_bytes([c[0], c[1], c[2], a])
}

pub(crate) fn pack_rgb(c: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, c[0], c[1], c[2]])
}

pub(crate) fn paint_poly(
    window: &mut Window,
    pts: &[Point<Pixels>],
    color: u32,
    alpha: u8,
    stroke_w: Option<f32>,
    close: bool,
) {
    if pts.len() < 2 {
        return;
    }
    let mut p = match stroke_w {
        Some(sw) => PathBuilder::stroke(px(sw)),
        None => PathBuilder::fill(),
    };
    p.move_to(pts[0]);
    for q in &pts[1..] {
        p.line_to(*q);
    }
    if close {
        p.close();
    }
    if let Ok(path) = p.build() {
        window.paint_path(path, rgba((color << 8) | alpha as u32));
    }
}

/// Authentic DualShock 4 front-view renderer with sculpted stick lobes,
/// inward-pointing D-pad keys, trapezoidal touchpad, and clean blank Home button.
pub(crate) fn pad_view(
    s: PadState,
    light: Option<[u8; 3]>,
    dz_l: f32,
    dz_r: f32,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
            let u = (w / 184.).min(h / 128.).max(0.5);
            let c = b.center();
            let pt = |x: f32, y: f32| point(c.x + px(x * u), c.y + px((y + 4.0) * u));
            let down = |name: &str| s.buttons & btn_from_name(name) != 0;
            let lc = light.unwrap_or([79, 140, 255]);

            // Soft ambient lightbar wash behind the top edge
            let wash = Bounds::new(pt(-48., -68.), size(px(96. * u), px(34. * u)));
            window.paint_quad(fill(wash, rgba(pack_rgba(lc, 0x18))).corner_radii(px(17. * u)));

            // Drop shadow
            let shadow: Vec<Point<Pixels>> = controller_outline()
                .iter()
                .map(|&(x, y)| pt(x, y + 3.0))
                .collect();
            paint_poly(window, &shadow, 0x000000, 0x5c, None, true);

            // Contoured L2 / R2 triggers tucked cleanly behind L1 / R1 bumpers
            for (side, val, name) in [(-1.0_f32, s.l2, "l1"), (1.0_f32, s.r2, "r1")] {
                let clamped = val.clamp(0.0, 1.0);
                let trig_pts: Vec<Point<Pixels>> = geo::TRIGGER_POLY
                    .iter()
                    .map(|&(x, y)| pt(side * x, y))
                    .collect();
                paint_poly(window, &trig_pts, 0x0d121b, 0xff, None, true);
                if clamped > 0.01 {
                    let fill_alpha = (0x55 as f32 + clamped * 0xaa as f32) as u8;
                    let fill_pts: Vec<Point<Pixels>> = geo::TRIGGER_POLY
                        .iter()
                        .map(|&(x, y)| {
                            let scaled_y = -49.6 + (y + 49.6) * (0.28 + 0.72 * clamped);
                            pt(side * x, scaled_y)
                        })
                        .collect();
                    paint_poly(window, &fill_pts, ACCENT, fill_alpha, None, true);
                }
                paint_poly(
                    window,
                    &trig_pts,
                    if clamped > 0.02 { ACCENT_HI } else { 0x394761 },
                    0xf2,
                    Some(1.1),
                    true,
                );

                let b_on = down(name);
                let bump_pts: Vec<Point<Pixels>> = geo::BUMPER_POLY
                    .iter()
                    .map(|&(x, y)| pt(side * x, y))
                    .collect();
                paint_poly(
                    window,
                    &bump_pts,
                    if b_on { ACCENT } else { 0x171d29 },
                    0xff,
                    None,
                    true,
                );
                paint_poly(
                    window,
                    &bump_pts,
                    if b_on { ACCENT_HI } else { 0x526280 },
                    0xf5,
                    Some(1.15),
                    true,
                );
            }

            // Main body fill + clean crisp outline
            let body: Vec<Point<Pixels>> = controller_outline()
                .iter()
                .map(|&(x, y)| pt(x, y))
                .collect();
            paint_poly(window, &body, 0x151b26, 0xff, None, true);
            paint_poly(window, &body, 0xd4dceb, 0xe8, Some(1.6), true);

            // Subtle inner recessed grip seam lines (DS4 matte-to-textured split)
            for side in [-1.0_f32, 1.0_f32] {
                let seam = [
                    pt(side * 66.5, -26.0),
                    pt(side * 64.5, -8.0),
                    pt(side * 66.5, 14.0),
                    pt(side * 69.5, 36.0),
                ];
                paint_poly(window, &seam, 0x8ea0c0, 0x26, Some(0.9), false);
            }

            // Subtle circular shell wells around D-pad and face button clusters
            for (cx_w, cy_w) in [geo::DPAD_CENTER, geo::FACE_CENTER] {
                let wr = 18.8;
                let well = Bounds::new(
                    pt(cx_w - wr, cy_w - wr),
                    size(px(wr * 2. * u), px(wr * 2. * u)),
                );
                window.paint_quad(quad(
                    well,
                    px(wr * u),
                    rgb(0x111620),
                    px(1.0),
                    rgba(0xffffff_18),
                    BorderStyle::default(),
                ));
            }

            // Trapezoidal touchpad (dot-matrix removed for lighter GPUI rendering)
            let tp_on = down("touchpad");
            let tp = [
                pt(-geo::TP_TOP_HW, geo::TP_TOP_Y),
                pt(geo::TP_TOP_HW, geo::TP_TOP_Y),
                pt(geo::TP_BOT_HW, geo::TP_BOT_Y),
                pt(-geo::TP_BOT_HW, geo::TP_BOT_Y),
            ];
            paint_poly(
                window,
                &tp,
                if tp_on { ACCENT } else { 0x0e131b },
                0xff,
                None,
                true,
            );
            paint_poly(
                window,
                &tp,
                if tp_on { ACCENT_HI } else { pack_rgb(lc) },
                if tp_on { 0xff } else { 0x60 },
                Some(1.2),
                true,
            );

            // Lightbar strip across top rim of touchpad
            let (lx, ly, half) = geo::LIGHTBAR;
            let glow = Bounds::new(
                pt(lx - half - 4., ly - 4.2),
                size(px((half + 4.) * 2. * u), px(8.4 * u)),
            );
            window.paint_quad(fill(glow, rgba(pack_rgba(lc, 0x2e))).corner_radii(px(4.2 * u)));
            let strip = Bounds::new(
                pt(lx - half, ly - 1.3),
                size(px(half * 2. * u), px(2.6 * u)),
            );
            window.paint_quad(fill(strip, rgb(pack_rgb(lc))).corner_radii(px(1.3 * u)));
            let fil = Bounds::new(
                pt(lx - half * 0.86, ly - 0.45),
                size(px(half * 1.72 * u), px(0.9 * u)),
            );
            window.paint_quad(fill(fil, rgba(0xffffff_70)).corner_radii(px(0.45 * u)));

            // Share / Options vertical rounded capsules
            for ((bx, by), name) in [(geo::SHARE, "share"), (geo::OPTIONS, "options")] {
                let on = down(name);
                let pill = Bounds::new(pt(bx - 1.9, by - 4.1), size(px(3.8 * u), px(8.2 * u)));
                window.paint_quad(quad(
                    pill,
                    px(1.9 * u),
                    rgb(if on { ACCENT } else { 0x1b2231 }),
                    px(1.1),
                    rgb(if on { ACCENT_HI } else { 0xa5b3cc }),
                    BorderStyle::default(),
                ));
            }

            // Authentic 3-row staggered DualShock 4 speaker grille (4-5-4 holes)
            for (x, y) in geo::DOTS {
                let d = Bounds::new(pt(x - 0.65, y - 0.65), size(px(1.3 * u), px(1.3 * u)));
                window.paint_quad(fill(d, rgb(0x8897b3)).corner_radii(px(0.65 * u)));
            }

            // D-pad: 4 discrete PlayStation keys pointing INWARD toward the center
            let (dx, dy) = geo::DPAD_CENTER;
            let (tip, sh, out, hw) = (
                geo::DPAD_INNER_TIP,
                geo::DPAD_SHOULDER,
                geo::DPAD_OUTER,
                geo::DPAD_HALF,
            );
            let ch = 1.25;
            for (name, fx, fy) in [
                ("up", 0.0_f32, -1.0_f32),
                ("down", 0.0, 1.0),
                ("left", -1.0, 0.0),
                ("right", 1.0, 0.0),
            ] {
                let key = [
                    (tip, 0.0),
                    (sh, hw),
                    (out - ch, hw),
                    (out, hw - ch),
                    (out, -hw + ch),
                    (out - ch, -hw),
                    (sh, -hw),
                ]
                .map(|(a, b)| pt(dx + fx * a - fy * b, dy + fy * a + fx * b));
                let pressed = down(name);
                paint_poly(
                    window,
                    &key,
                    if pressed { ACCENT } else { 0x1d2434 },
                    0xff,
                    None,
                    true,
                );
                paint_poly(
                    window,
                    &key,
                    if pressed { ACCENT_HI } else { 0xbcc8de },
                    0xf2,
                    Some(1.15),
                    true,
                );
            }

            // Face buttons: Triangle / Square / Circle / Cross
            let face_meta = [
                ("triangle", 0x38d9a9_u32),
                ("square", 0xf472b6_u32),
                ("circle", 0xf87171_u32),
                ("cross", 0x60a5fa_u32),
            ];
            for (name, ox, oy) in geo::FACE {
                let r = geo::FACE_R;
                let pressed = down(name);
                let col = face_meta
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, k)| *k)
                    .unwrap_or(SHELL_EDGE);
                let bx = geo::FACE_CENTER.0 + ox;
                let by = geo::FACE_CENTER.1 + oy;
                let area = Bounds::new(pt(bx - r, by - r), size(px(r * 2. * u), px(r * 2. * u)));
                window.paint_quad(quad(
                    area,
                    px(r * u),
                    rgb(if pressed { col } else { 0x171d29 }),
                    px(1.25),
                    if pressed {
                        rgba(0xffffff_e8)
                    } else {
                        rgba((col << 8) | 0x99)
                    },
                    BorderStyle::default(),
                ));
                let glyph_col = if pressed { 0xffffff } else { col };
                let sw = (1.1 * u).max(1.05);
                // All four are stroked paths with one line weight. Sizes are in
                // controller units inside a button of radius 5.4.
                let stroke = |window: &mut Window, pts: &[Point<Pixels>], close: bool| {
                    paint_poly(window, pts, glyph_col, 0xf5, Some(sw), close);
                };
                match name {
                    "triangle" => {
                        let (tr, cy) = (2.9, by + 0.5);
                        stroke(window, &[
                            pt(bx, cy - tr),
                            pt(bx + tr * 0.866, cy + tr * 0.5),
                            pt(bx - tr * 0.866, cy + tr * 0.5),
                        ], true);
                    }
                    "square" => {
                        let s = 2.2;
                        stroke(window, &[
                            pt(bx - s, by - s),
                            pt(bx + s, by - s),
                            pt(bx + s, by + s),
                            pt(bx - s, by + s),
                        ], true);
                    }
                    "circle" => {
                        let pts: Vec<_> = (0..32)
                            .map(|i| {
                                let a = i as f32 / 32.0 * std::f32::consts::TAU;
                                pt(bx + 2.55 * a.cos(), by + 2.55 * a.sin())
                            })
                            .collect();
                        stroke(window, &pts, true);
                    }
                    "cross" => {
                        let d = 2.1;
                        stroke(window, &[pt(bx - d, by - d), pt(bx + d, by + d)], false);
                        stroke(window, &[pt(bx + d, by - d), pt(bx - d, by + d)], false);
                    }
                    _ => {}
                }
            }

            // Analog sticks — fully enclosed by sculpted lower lobes
            for (i, (x, y, name, dz)) in [
                (s.lx, s.ly, "l3", dz_l),
                (s.rx, s.ry, "r3", dz_r),
            ]
            .into_iter()
            .enumerate()
            {
                let (sx, sy) = geo::STICKS[i];
                let collar = Bounds::new(
                    pt(sx - geo::STICK_R, sy - geo::STICK_R),
                    size(px(geo::STICK_R * 2. * u), px(geo::STICK_R * 2. * u)),
                );
                window.paint_quad(quad(
                    collar,
                    px(geo::STICK_R * u),
                    rgb(0x0d121a),
                    px(1.3),
                    rgb(0xa8b6cf),
                    BorderStyle::default(),
                ));
                if dz > 0.005 {
                    let dz_r = (geo::STICK_R * dz.clamp(0.0, 0.4)).max(1.2);
                    let dz_area = Bounds::new(
                        pt(sx - dz_r, sy - dz_r),
                        size(px(dz_r * 2. * u), px(dz_r * 2. * u)),
                    );
                    window.paint_quad(quad(
                        dz_area,
                        px(dz_r * u),
                        rgba(0x4f8cff_18),
                        px(0.9),
                        rgba(0x4f8cff_4a),
                        BorderStyle::default(),
                    ));
                }
                let r = geo::STICK_CAP_R;
                let cap_x = sx + x * 3.8;
                let cap_y = sy - y * 3.8;
                let pressed = down(name);
                let moved = x * x + y * y > 0.01;
                let cap = Bounds::new(pt(cap_x - r, cap_y - r), size(px(r * 2. * u), px(r * 2. * u)));
                window.paint_quad(quad(
                    cap,
                    px(r * u),
                    rgb(if pressed {
                        ACCENT
                    } else if moved {
                        0x1f2e48
                    } else {
                        0x1c2333
                    }),
                    px(1.25),
                    rgb(if pressed {
                        ACCENT_HI
                    } else if moved {
                        ACCENT
                    } else {
                        0xbcc8de
                    }),
                    BorderStyle::default(),
                ));
                let ir = r * 0.56;
                let inner = Bounds::new(
                    pt(cap_x - ir, cap_y - ir),
                    size(px(ir * 2. * u), px(ir * 2. * u)),
                );
                window.paint_quad(quad(
                    inner,
                    px(ir * u),
                    rgb(if pressed { 0x2a5ab8 } else { 0x0c1018 }),
                    px(0.85),
                    rgba(if pressed { 0xffffff_38 } else { 0xffffff_16 }),
                    BorderStyle::default(),
                ));
            }

            // Center Home / PS button — clean blank recessed circle
            let ps_on = down("ps");
            let ps_area = Bounds::new(
                pt(geo::PS.0 - geo::PS_R, geo::PS.1 - geo::PS_R),
                size(px(geo::PS_R * 2. * u), px(geo::PS_R * 2. * u)),
            );
            window.paint_quad(quad(
                ps_area,
                px(geo::PS_R * u),
                rgb(if ps_on { ACCENT } else { 0x131823 }),
                px(1.25),
                rgb(if ps_on { ACCENT_HI } else { 0xbcc8de }),
                BorderStyle::default(),
            ));
            let ps_ir = geo::PS_R * 0.62;
            let ps_inner = Bounds::new(
                pt(geo::PS.0 - ps_ir, geo::PS.1 - ps_ir),
                size(px(ps_ir * 2. * u), px(ps_ir * 2. * u)),
            );
            window.paint_quad(quad(
                ps_inner,
                px(ps_ir * u),
                rgba(0x000000_00),
                px(0.8),
                rgba(if ps_on { 0xffffff_58 } else { 0xffffff_16 }),
                BorderStyle::default(),
            ));
        },
    )
    .size_full()
}

fn main() {
    if !ensure_single_instance() {
        return;
    }
    gpui_platform::application().run(|cx: &mut App| {
        let (w, h) = saved_window_size().unwrap_or((1020., 680.));
        let bounds = Bounds::centered(None, size(px(w.max(880.)), px(h.max(590.))), cx);
        // "Run at startup" passes --minimized: start hidden, but only if the tray is on.
        std::thread::spawn(hidhide::restore_if_idle);
        let start_hidden = std::env::args().any(|a| a == "--minimized") && load_config().to_tray;
        let options = WindowOptions {
            show: !start_hidden,
            focus: !start_hidden,
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(880.), px(590.))),
            titlebar: Some(TitlebarOptions {
                title: Some(APP.into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.open_window(options, move |window, cx| {
            let hwnd = match HasWindowHandle::window_handle(window)
                .ok()
                .map(|handle| handle.as_raw())
            {
                #[cfg(windows)]
                Some(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
                #[cfg(target_os = "linux")]
                Some(RawWindowHandle::Xlib(handle)) => handle.window as isize,
                #[cfg(target_os = "linux")]
                Some(RawWindowHandle::Xcb(handle)) => handle.window.get() as isize,
                _ => 0,
            };
            APP_HWND.store(hwnd, Ordering::Release);
            install_minimize_to_tray_hook();
            window.on_window_should_close(cx, move |_, _| {
                if TRAY_READY.load(Ordering::Acquire) {
                    hide_native_window(hwnd);
                    false
                } else {
                    flush_config_writes();
                    true
                }
            });
            let view = cx.new(HomeView::new);
            if start_hidden {
                if TRAY_READY.load(Ordering::Acquire) {
                    APP_VISIBLE.store(false, Ordering::Release);
                } else {
                    window.activate_window(); // no tray icon to reopen from
                }
            }
            view
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
