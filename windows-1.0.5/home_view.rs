mod dashboard;
mod profiles;
mod settings;
mod lightbar;
mod tester;
mod update;

use tester::stick_scope;

use crate::theme::Theme;
use crate::{
    btn, delete_profile, hsv_to_rgb, light_color, list_profiles, load_config, now_secs, pad_view,
    profiles_dir, rgb_to_hsv, save_config, set_startup, save_profile, flush_config_writes, note_window_size, Bridge, Config, LightMode, PadState,
    Status, APP, MAX_DEADZONE,
};
use gpui::{
    canvas, deferred, div, fill, point, prelude::*, px, quad, rgb, rgba, size, BorderStyle, Bounds,
    ClipboardItem, Context, DragMoveEvent, FocusHandle, FontWeight, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, Render,
    Window,
};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Home,
    ControllerTest,
    Settings,
    Lightbar,
}

struct DragGhost;
impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

struct SliderDrag(SliderId);
struct WheelDrag;

#[derive(Clone, Copy, PartialEq, Eq)]
enum OpenDropdown {
    None,
    Profile,
    Touchpad,
    Remap(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SliderId {
    LeftDz = 0,
    RightDz = 1,
    TriggerDz = 2,
    Brightness = 3,
    Speed = 4,
    Hue = 5,
    Sat = 6,
    Val = 7,
}

#[derive(Clone, Copy)]
enum NavIcon {
    Home,
    Gamepad,
    Sliders,
    Lightbar,
}

const PRESETS: [(&str, [u8; 3]); 8] = [
    ("PS Blue", [0, 112, 255]),
    ("Ice Cyan", [0, 215, 230]),
    ("Violet", [145, 70, 255]),
    ("Magenta", [255, 45, 195]),
    ("Crimson", [255, 50, 72]),
    ("Amber", [255, 150, 35]),
    ("Emerald", [42, 220, 140]),
    ("White", [235, 242, 255]),
];

const BUTTON_LABELS: [(u32, &str, &str); 16] = [
    (btn::CROSS, "Cross", "A"),
    (btn::CIRCLE, "Circle", "B"),
    (btn::SQUARE, "Square", "X"),
    (btn::TRIANGLE, "Triangle", "Y"),
    (btn::L1, "L1", "LB"),
    (btn::R1, "R1", "RB"),
    (btn::L3, "L3", "LS"),
    (btn::R3, "R3", "RS"),
    (btn::SHARE, "Share", "Back"),
    (btn::OPTIONS, "Options", "Start"),
    (btn::PS, "PS", "Guide"),
    (btn::TOUCHPAD, "Touchpad", "TP"),
    (btn::UP, "Up", "D-Up"),
    (btn::DOWN, "Down", "D-Down"),
    (btn::LEFT, "Left", "D-Left"),
    (btn::RIGHT, "Right", "D-Right"),
];

#[derive(Clone, PartialEq)]
enum ManualUpdate {
    Idle,
    Checking,
    UpToDate,
    Newer(String),
    Failed,
}

pub struct HomeView {
    pub theme: Theme,
    pub tab: ActiveTab,
    pub bridge: Bridge,
    cfg: Config,
    editing_slot: usize,
    picker_hsv: [(f32, f32, f32); 2],
    dragging: Rc<Cell<Option<SliderId>>>,
    wheel_dragging: Rc<Cell<bool>>,
    dirty_save: bool,
    slider_bounds: Rc<[Cell<Bounds<Pixels>>; 8]>,
    wheel_bounds: Rc<Cell<Bounds<Pixels>>>,
    feedback: Option<(String, bool)>,
    last_pad: PadState,
    last_status: Status,
    last_running: bool,
    profiles: Vec<String>,
    profile_name: String,
    saving_profile: bool,
    update_checked: bool,
    update_url: Option<String>,
    /// Result of the "Check for updates" button in Settings.
    manual_update: ManualUpdate,
    /// Controller state at the last real movement, and when that was.
    moved: (PadState, std::time::Instant),
    /// Profile awaiting a second Delete click, and when the first one happened.
    confirm_delete: Option<(String, std::time::Instant)>,
    /// The success message on screen and when it first appeared.
    feedback_seen: Option<(String, std::time::Instant)>,
    profile_focus: FocusHandle,
    open_dropdown: OpenDropdown,
    dd_closed_at: Option<std::time::Instant>,
    _tray_icon: Option<tray_icon::TrayIcon>,
}

fn build_tray_icon() -> Option<(
    tray_icon::TrayIcon,
    tray_icon::menu::MenuItem,
    tray_icon::menu::MenuItem,
)> {
    use tray_icon::menu::{Menu, MenuItem};
    let menu = Menu::new();
    let show_item = MenuItem::new("Open PadBridge", true, None);
    let quit_item = MenuItem::new("Quit", true, None);
    let _ = menu.append(&show_item);
    let _ = menu.append(&quit_item);
    let pixels = include_bytes!("tray.rgba").to_vec();
    let icon = tray_icon::Icon::from_rgba(pixels, 32, 32).ok()?;
    let tray = tray_icon::TrayIconBuilder::new()
        .with_tooltip("PadBridge — running in background")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .build()
        .ok()?;
    Some((tray, show_item, quit_item))
}

fn color_u32(c: [u8; 3]) -> u32 {
    ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32)
}

fn color_rgba(c: [u8; 3], a: u8) -> u32 {
    ((c[0] as u32) << 24) | ((c[1] as u32) << 16) | ((c[2] as u32) << 8) | (a as u32)
}

fn nav_icon(kind: NavIcon, color: gpui::Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let cx = b.center().x;
            let cy = b.center().y;
            let p = |x: f32, y: f32| point(cx + px(x), cy + px(y));
            let stroke = |window: &mut Window, pts: &[Point<Pixels>], close: bool| {
                let mut pb = PathBuilder::stroke(px(1.35));
                pb.move_to(pts[0]);
                for q in &pts[1..] {
                    pb.line_to(*q);
                }
                if close {
                    pb.close();
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            };
            match kind {
                NavIcon::Home => {
                    stroke(window, &[p(-5.5, -0.5), p(0.0, -5.5), p(5.5, -0.5)], false);
                    stroke(
                        window,
                        &[p(-4.0, -0.5), p(-4.0, 5.0), p(4.0, 5.0), p(4.0, -0.5)],
                        false,
                    );
                }
                NavIcon::Gamepad => {
                    let outline = [
                        p(-3.5, -3.2), p(3.5, -3.2), p(5.8, -1.6), p(6.8, 3.6),
                        p(5.2, 4.4), p(3.6, 1.8), p(-3.6, 1.8), p(-5.2, 4.4),
                        p(-6.8, 3.6), p(-5.8, -1.6),
                    ];
                    stroke(window, &outline, true);
                    stroke(window, &[p(-3.8, -0.8), p(-1.6, -0.8)], false);
                    stroke(window, &[p(-2.7, -1.9), p(-2.7, 0.3)], false);
                    let d1 = Bounds::new(p(1.6, -1.9), size(px(1.5), px(1.5)));
                    let d2 = Bounds::new(p(3.2, -0.6), size(px(1.5), px(1.5)));
                    window.paint_quad(fill(d1, color).corner_radii(px(0.75)));
                    window.paint_quad(fill(d2, color).corner_radii(px(0.75)));
                }
                NavIcon::Sliders => {
                    for (y, kx) in [(-3.8_f32, -1.8_f32), (0.0, 2.2), (3.8, -0.5)] {
                        stroke(window, &[p(-5.5, y), p(5.5, y)], false);
                        let knob = Bounds::new(p(kx - 1.7, y - 1.7), size(px(3.4), px(3.4)));
                        window.paint_quad(quad(
                            knob,
                            px(1.7),
                            rgb(0x090b10),
                            px(1.3),
                            color,
                            BorderStyle::default(),
                        ));
                    }
                }
                NavIcon::Lightbar => {
                    let bar = Bounds::new(p(-5.8, -1.5), size(px(11.6), px(3.0)));
                    window.paint_quad(quad(
                        bar,
                        px(1.5),
                        rgba(0x000000_00),
                        px(1.3),
                        color,
                        BorderStyle::default(),
                    ));
                    for (x, y1, y2) in [
                        (-3.2_f32, -4.8_f32, -3.1_f32),
                        (0.0, -5.6, -3.3),
                        (3.2, -4.8, -3.1),
                    ] {
                        stroke(window, &[p(x, y1), p(x, y2)], false);
                    }
                }
            }
        },
    )
    .size(px(16.))
    .flex_shrink_0()
}

/// Subtle PlayStation △ ○ × □ vector strip under the brand name.
fn ps_symbols_strip() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |b, _, window, _| {
            let cy = b.center().y;
            let x0 = b.origin.x + px(3.5);
            let step = px(9.5);
            let stroke = |window: &mut Window, pts: &[Point<Pixels>], col: u32, close: bool| {
                let mut pb = PathBuilder::stroke(px(1.05));
                pb.move_to(pts[0]);
                for q in &pts[1..] {
                    pb.line_to(*q);
                }
                if close {
                    pb.close();
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, rgba((col << 8) | 0xb0));
                }
            };
            // Triangle
            let tx = x0;
            stroke(
                window,
                &[
                    point(tx, cy - px(2.6)),
                    point(tx + px(2.6), cy + px(2.2)),
                    point(tx - px(2.6), cy + px(2.2)),
                ],
                0x38d9a9,
                true,
            );
            // Circle
            let cx_c = x0 + step;
            let ci = Bounds::new(point(cx_c - px(2.4), cy - px(2.4)), size(px(4.8), px(4.8)));
            window.paint_quad(quad(
                ci,
                px(2.4),
                rgba(0x000000_00),
                px(1.05),
                rgba(0xf87171_b0),
                BorderStyle::default(),
            ));
            // Cross
            let xx = x0 + step * 2.;
            stroke(
                window,
                &[point(xx - px(2.2), cy - px(2.2)), point(xx + px(2.2), cy + px(2.2))],
                0x60a5fa,
                false,
            );
            stroke(
                window,
                &[point(xx + px(2.2), cy - px(2.2)), point(xx - px(2.2), cy + px(2.2))],
                0x60a5fa,
                false,
            );
            // Square
            let sx = x0 + step * 3.;
            let sq = Bounds::new(point(sx - px(2.2), cy - px(2.2)), size(px(4.4), px(4.4)));
            window.paint_quad(quad(
                sq,
                px(0.5),
                rgba(0x000000_00),
                px(1.05),
                rgba(0xf472b6_b0),
                BorderStyle::default(),
            ));
        },
    )
    .w(px(38.))
    .h(px(9.))
}

/// The same artwork as the Windows icon, so the sidebar logo stays sharp.
fn brand_mark(_accent: gpui::Rgba) -> impl IntoElement {
    static LOGO: std::sync::OnceLock<std::sync::Arc<gpui::Image>> = std::sync::OnceLock::new();
    let logo = LOGO.get_or_init(|| {
        std::sync::Arc::new(gpui::Image::from_bytes(
            gpui::ImageFormat::Png,
            include_bytes!("app_logo.png").to_vec(),
        ))
    });
    gpui::img(logo.clone()).size(px(32.)).flex_shrink_0()
}

/// Clean standalone glowing LED lightbar preview for Lightbar Studio.
fn ds4_lightbar_closeup(live_rgb: [u8; 3]) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let c = b.center();
            let bar_w = (f32::from(b.size.width) * 0.62).clamp(180., 360.);

            // Layered soft optical ambient halos centered on the strip.
            let g3 = Bounds::new(
                point(c.x - px(bar_w * 0.5 + 34.), c.y - px(28.)),
                size(px(bar_w + 68.), px(56.)),
            );
            window.paint_quad(fill(g3, rgba(color_rgba(live_rgb, 0x1a))).corner_radii(px(28.)));
            let g2 = Bounds::new(
                point(c.x - px(bar_w * 0.5 + 16.), c.y - px(15.)),
                size(px(bar_w + 32.), px(30.)),
            );
            window.paint_quad(fill(g2, rgba(color_rgba(live_rgb, 0x36))).corner_radii(px(15.)));
            let g1 = Bounds::new(
                point(c.x - px(bar_w * 0.5 + 5.), c.y - px(8.)),
                size(px(bar_w + 10.), px(16.)),
            );
            window.paint_quad(fill(g1, rgba(color_rgba(live_rgb, 0x68))).corner_radii(px(8.)));

            // Solid LED core strip.
            let core = Bounds::new(
                point(c.x - px(bar_w * 0.5), c.y - px(4.5)),
                size(px(bar_w), px(9.)),
            );
            window.paint_quad(fill(core, rgb(color_u32(live_rgb))).corner_radii(px(4.5)));

            // Crisp white center filament highlight.
            let fil = Bounds::new(
                point(c.x - px(bar_w * 0.44), c.y - px(1.1)),
                size(px(bar_w * 0.88), px(2.2)),
            );
            window.paint_quad(fill(fil, rgba(0xffffff_78)).corner_radii(px(1.1)));
        },
    )
    .w_full()
    .h(px(84.))
}

impl HomeView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let cfg = load_config();
        let auto_start = cfg.auto_start;
        let tray_enabled = cfg.to_tray;
        let hsv0 = rgb_to_hsv(cfg.light_color);
        let hsv1 = rgb_to_hsv(cfg.light_color2);
        let bridge = Bridge::new(cfg.clone());
        if auto_start {
            bridge.start();
        }
        let tray_parts = if tray_enabled {
            build_tray_icon()
        } else {
            None
        };
        crate::TRAY_READY.store(tray_parts.is_some(), Ordering::Release);
        let (tray_icon, show_item, quit_item) = match tray_parts {
            Some((icon, show, quit)) => (Some(icon), Some(show), Some(quit)),
            None => (None, None, None),
        };

        let last_status = bridge.status();
        let last_running = bridge.is_running();
        let last_pad = bridge.snapshot();

        // Menu IDs never change, so copy them once instead of on every tick.
        let show_id = show_item.as_ref().map(|item| item.id().clone());
        let quit_id = quit_item.as_ref().map(|item| item.id().clone());

        cx.spawn(async move |this, cx| loop {
            let interval_ms = this
                .update(cx, |this, _| {
                    if !crate::APP_VISIBLE.load(Ordering::Acquire) {
                        350
                    } else {
                        // Animated light modes (Rainbow, Breathe, Fade) change the
                        // light bar preview on the dashboard and the tester too.
                        let light_animated = this.cfg.light_mode.animated();
                        match this.tab {
                            // Frames are driven by the display while a pad is connected (see render).
                            ActiveTab::ControllerTest if this.last_pad.connected => 50,
                            ActiveTab::ControllerTest if light_animated => 33,
                            ActiveTab::ControllerTest => 200,
                            ActiveTab::Lightbar if light_animated => 33,
                            ActiveTab::Home if light_animated || (this.last_pad.connected && this.last_pad.charging) => 50,
                            // Idle pages: status and battery changes may show ~0.2 s later.
                            _ => 200,
                        }
                    }
                })
                .unwrap_or(200);
            cx.background_executor()
                .timer(Duration::from_millis(interval_ms))
                .await;
            if this
                .update(cx, |this, cx| {
                    let mut should_show = false;
                    let mut should_quit = false;
                    while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
                        if matches!(
                            event,
                            tray_icon::TrayIconEvent::Click {
                                button: tray_icon::MouseButton::Left,
                                ..
                            } | tray_icon::TrayIconEvent::DoubleClick {
                                button: tray_icon::MouseButton::Left,
                                ..
                            }
                        ) {
                            should_show = true;
                        }
                    }
                    while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                        if Some(event.id.clone()) == show_id {
                            should_show = true;
                        }
                        if Some(event.id) == quit_id {
                            should_quit = true;
                        }
                    }
                    if should_show || crate::shown_externally() {
                        // Applies the window's saved size the first time after a hidden start.
                        cx.defer(|cx| {
                            for window in cx.windows() {
                                let _ = window.update(cx, |_, window, _| window.activate_window());
                            }
                        });
                        crate::show_from_tray();
                        cx.notify();
                    }
                    if should_quit {
                        crate::uninstall_minimize_to_tray_hook();
                        this.bridge.request_stop_for_exit();
                        flush_config_writes(); std::process::exit(0);
                    }
                    if !crate::APP_VISIBLE.load(Ordering::Acquire) {
                        return;
                    }
                    this.expire_notices(cx);
                    let status = this.bridge.status();
                    let running = this.bridge.is_running();
                    let pad = this.bridge.snapshot();
                    let light_animated = this.cfg.light_mode.animated();
                    // On the dashboard only the charging battery icon pulses; a USB
                    // pad that isn't charging has no animation unless the light mode is animated.
                    let animated_view = match this.tab {
                        ActiveTab::Lightbar | ActiveTab::ControllerTest => light_animated,
                        ActiveTab::Home => light_animated || (pad.connected && pad.charging),
                        ActiveTab::Settings => false,
                    };
                    let changed = match this.tab {
                        ActiveTab::ControllerTest => {
                            // Ignore tiny stick/trigger jitter while the tester is idle
                            // (the same 0.03 threshold as recently_moved). For a second
                            // after real movement, or once jitter adds up past 0.03
                            // from what is drawn, every change still redraws.
                            let live = this.recently_moved(&pad);
                            let last = &this.last_pad;
                            let axis_delta = [
                                (pad.lx, last.lx), (pad.ly, last.ly), (pad.rx, last.rx),
                                (pad.ry, last.ry), (pad.l2, last.l2), (pad.r2, last.r2),
                            ]
                            .iter()
                            .map(|(a, b)| (a - b).abs())
                            .fold(0.0_f32, f32::max);
                            let axes_changed = axis_delta > 0.0 && (live || axis_delta > 0.03);
                            axes_changed
                                || pad.buttons != last.buttons
                                || pad.connected != last.connected
                                || pad.battery != last.battery
                                || pad.charging != last.charging
                                || pad.usb != last.usb
                                || pad.rate_hz != last.rate_hz
                                || pad.delay_us != last.delay_us
                                || status != this.last_status
                                || running != this.last_running
                                || animated_view
                        }
                        _ => {
                            status != this.last_status
                                || running != this.last_running
                                || pad.connected != this.last_pad.connected
                                || pad.battery != this.last_pad.battery
                                || pad.charging != this.last_pad.charging
                                || pad.usb != this.last_pad.usb
                                // Only the dashboard shows the report rate.
                                || (this.tab == ActiveTab::Home && pad.rate_hz != this.last_pad.rate_hz)
                                || animated_view
                        }
                    };
                    if changed {
                        this.last_pad = pad;
                        this.last_status = status;
                        this.last_running = running;
                        cx.notify();
                    }
                })
                .is_err()
            {
                break;
            }
        })
        .detach();

        Self {
            theme: Theme::slate_dark(),
            tab: ActiveTab::Home,
            bridge,
            cfg,
            editing_slot: 0,
            picker_hsv: [hsv0, hsv1],
            dragging: Rc::new(Cell::new(None)),
            wheel_dragging: Rc::new(Cell::new(false)),
            dirty_save: false,
            slider_bounds: Rc::new(std::array::from_fn(|_| Cell::new(Bounds::default()))),
            wheel_bounds: Rc::new(Cell::new(Bounds::default())),
            feedback: None,
            last_pad,
            last_status,
            last_running,
            profiles: list_profiles(),
            profile_name: String::new(),
            saving_profile: false,
            update_checked: false,
            update_url: None,
            manual_update: ManualUpdate::Idle,
            moved: (PadState::default(), std::time::Instant::now()),
            confirm_delete: None,
            feedback_seen: None,
            profile_focus: cx.focus_handle(),
            open_dropdown: OpenDropdown::None,
            dd_closed_at: None,
            _tray_icon: tray_icon,
        }
    }

    /// Clears success messages after 4 s and a pending delete after 4 s.
    /// Errors stay until the next action.
    fn expire_notices(&mut self, cx: &mut Context<Self>) {
        let limit = Duration::from_secs(4);
        if self.confirm_delete.as_ref().is_some_and(|(_, at)| at.elapsed() >= limit) {
            self.confirm_delete = None;
            cx.notify();
        }
        let current = match &self.feedback {
            Some((text, false)) if !self.saving_profile => Some(text.clone()),
            _ => None,
        };
        match (current, &self.feedback_seen) {
            (Some(text), Some((seen, at))) if text == *seen => {
                if at.elapsed() >= limit {
                    self.feedback = None;
                    self.feedback_seen = None;
                    cx.notify();
                }
            }
            (Some(text), _) => self.feedback_seen = Some((text, std::time::Instant::now())),
            (None, _) => self.feedback_seen = None,
        }
    }

    /// True for a second after any press or movement. The small threshold keeps
    /// ordinary stick noise from holding the tester at full frame rate.
    fn recently_moved(&mut self, pad: &PadState) -> bool {
        let last = &self.moved.0;
        let axes = [
            (pad.lx, last.lx), (pad.ly, last.ly), (pad.rx, last.rx),
            (pad.ry, last.ry), (pad.l2, last.l2), (pad.r2, last.r2),
        ];
        if pad.buttons != last.buttons || axes.iter().any(|(a, b)| (a - b).abs() > 0.03) {
            self.moved = (pad.clone(), std::time::Instant::now());
        }
        self.moved.1.elapsed() < Duration::from_secs(1)
    }

    fn mutate_cfg(&mut self, persist: bool, f: impl FnOnce(&mut Config)) {
        if persist {
            self.cfg = self.bridge.update_config(f);
            self.dirty_save = false;
        } else {
            f(&mut self.cfg);
            self.cfg = self.cfg.clone().sanitized();
            if let Ok(mut c) = self.bridge.cfg.write() {
                *c = self.cfg.clone();
                self.bridge.cfg_version.fetch_add(1, Ordering::Release);
            }
            self.dirty_save = true;
        }
    }

    fn flush_save(&mut self) {
        if self.dirty_save {
            save_config(&self.cfg);
            self.dirty_save = false;
        }
    }

    fn apply_slider_frac(&mut self, id: SliderId, frac: f32, persist: bool) {
        let f = frac.clamp(0.0, 1.0);
        match id {
            SliderId::LeftDz => {
                let v = (f * MAX_DEADZONE as f32).round() as u8;
                self.mutate_cfg(persist, |c| c.left_deadzone = v);
            }
            SliderId::RightDz => {
                let v = (f * MAX_DEADZONE as f32).round() as u8;
                self.mutate_cfg(persist, |c| c.right_deadzone = v);
            }
            SliderId::TriggerDz => {
                let v = (f * MAX_DEADZONE as f32).round() as u8;
                self.mutate_cfg(persist, |c| c.trigger_deadzone = v);
            }
            SliderId::Brightness => {
                let v = (f * 100.0).round() as u8;
                self.mutate_cfg(persist, |c| c.light_brightness = v);
            }
            SliderId::Speed => {
                let v = (1.0 + f * 99.0).round() as u8;
                self.mutate_cfg(persist, |c| c.light_speed = v);
            }
            SliderId::Hue | SliderId::Sat | SliderId::Val => {
                let slot = self.editing_slot.min(1);
                let (mut h, mut s, mut v) = self.picker_hsv[slot];
                match id {
                    SliderId::Hue => h = f.min(0.9999),
                    SliderId::Sat => s = f,
                    SliderId::Val => v = f,
                    _ => {}
                }
                self.picker_hsv[slot] = (h, s, v);
                let rgb_val = hsv_to_rgb(h, s, v);
                self.mutate_cfg(persist, |c| {
                    if slot == 0 {
                        c.light_color = rgb_val;
                    } else {
                        c.light_color2 = rgb_val;
                    }
                    if c.light_mode == LightMode::Stock {
                        c.light_mode = LightMode::Solid;
                    }
                });
            }
        }
    }

    fn frac_from_pos(&self, id: SliderId, pos_x: Pixels) -> Option<f32> {
        let b = self.slider_bounds[id as usize].get();
        let w = f32::from(b.size.width);
        if w <= 1.0 {
            return None;
        }
        Some(((f32::from(pos_x) - f32::from(b.origin.x)) / w).clamp(0.0, 1.0))
    }

    fn slider_track(
        &self,
        id: SliderId,
        frac: f32,
        fill_color: gpui::Rgba,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme;
        let bounds_pre = self.slider_bounds[id as usize].clone();
        let bounds_paint = self.slider_bounds[id as usize].clone();
        let dragging = self.dragging.clone();
        let active = dragging.get() == Some(id);
        let f = frac.clamp(0.0, 1.0);
        div()
            .id(("slider-track", id as usize))
            .flex_1()
            .min_w(px(100.))
            .h(px(28.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .cursor_pointer()
            .child(
                canvas(
                    move |b, _, _| {
                        bounds_pre.set(b);
                    },
                    move |b, _, window, _| {
                        bounds_paint.set(b);
                        let track_h = px(7.);
                        let track_y = b.origin.y + (b.size.height - track_h) * 0.5;
                        let track =
                            Bounds::new(point(b.origin.x, track_y), size(b.size.width, track_h));
                        window.paint_quad(fill(track, t.track_bg).corner_radii(px(3.5)));
                        let fill_w = px((f32::from(b.size.width) * f).max(0.0));
                        if fill_w > px(0.5) {
                            let bar =
                                Bounds::new(point(b.origin.x, track_y), size(fill_w, track_h));
                            window.paint_quad(fill(bar, fill_color).corner_radii(px(3.5)));
                        }
                        if active {
                            let halo = Bounds::new(
                                point(
                                    b.origin.x + fill_w - px(12.),
                                    b.origin.y + (b.size.height - px(24.)) * 0.5,
                                ),
                                size(px(24.), px(24.)),
                            );
                            window.paint_quad(
                                fill(halo, rgba(0x4f8cff_38)).corner_radii(px(12.)),
                            );
                        }
                        let knob_d = if active { px(17.) } else { px(15.) };
                        let knob_x = b.origin.x + fill_w - knob_d * 0.5;
                        let knob_y = b.origin.y + (b.size.height - knob_d) * 0.5;
                        let knob = Bounds::new(point(knob_x, knob_y), size(knob_d, knob_d));
                        window.paint_quad(quad(
                            knob,
                            knob_d * 0.5,
                            rgb(0xf8fafc),
                            px(2.0),
                            fill_color,
                            BorderStyle::default(),
                        ));
                    },
                )
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.dragging.set(Some(id));
                    if let Some(frac) = this.frac_from_pos(id, ev.position.x) {
                        this.apply_slider_frac(id, frac, true);
                    }
                    cx.notify();
                }),
            )
            .on_drag(SliderDrag(id), |_, _, _, cx| cx.new(|_| DragGhost))
            .on_drag_move::<SliderDrag>(cx.listener(
                move |this, ev: &DragMoveEvent<SliderDrag>, _, cx| {
                    if ev.drag(cx).0 != id {
                        return;
                    }
                    this.slider_bounds[id as usize].set(ev.bounds);
                    let w = f32::from(ev.bounds.size.width);
                    if w > 1.0 {
                        let frac = ((f32::from(ev.event.position.x)
                            - f32::from(ev.bounds.origin.x))
                            / w)
                            .clamp(0.0, 1.0);
                        this.dragging.set(Some(id));
                        this.apply_slider_frac(id, frac, false);
                        cx.notify();
                    }
                },
            ))
    }

    fn spectrum_bar(
        &self,
        id: SliderId,
        frac: f32,
        mode: u8,
        hue: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let bounds_pre = self.slider_bounds[id as usize].clone();
        let bounds_paint = self.slider_bounds[id as usize].clone();
        let active = self.dragging.get() == Some(id);
        let f = frac.clamp(0.0, 1.0);
        let cur_rgb = match mode {
            0 => hsv_to_rgb(f, 1.0, 1.0),
            1 => hsv_to_rgb(hue, f, 1.0),
            _ => hsv_to_rgb(hue, 1.0, f),
        };
        div()
            .id(("spectrum-bar", id as usize))
            .w_full()
            .min_w(px(120.))
            .h(px(28.))
            .flex_shrink_0()
            .cursor_pointer()
            .flex()
            .items_center()
            .child(
                canvas(
                    move |b, _, _| {
                        bounds_pre.set(b);
                    },
                    move |b, _, window, _| {
                        bounds_paint.set(b);
                        let bar_h = px(12.);
                        let bar_y = b.origin.y + (b.size.height - bar_h) * 0.5;
                        let total_w = f32::from(b.size.width).max(1.0);
                        let steps = 48usize;
                        let seg_w = total_w / steps as f32;
                        for i in 0..steps {
                            let t0 = i as f32 / (steps - 1) as f32;
                            let c = match mode {
                                0 => hsv_to_rgb(t0, 1.0, 1.0),
                                1 => hsv_to_rgb(hue, t0, 1.0),
                                _ => hsv_to_rgb(hue, 1.0, t0),
                            };
                            let r = if i == 0 || i == steps - 1 { px(4.) } else { px(0.) };
                            let seg = Bounds::new(
                                point(b.origin.x + px(i as f32 * seg_w), bar_y),
                                size(px(seg_w + 0.8), bar_h),
                            );
                            window.paint_quad(fill(seg, rgb(color_u32(c))).corner_radii(r));
                        }
                        let border =
                            Bounds::new(point(b.origin.x, bar_y), size(b.size.width, bar_h));
                        window.paint_quad(quad(
                            border,
                            px(6.),
                            rgba(0x000000_00),
                            px(1.0),
                            rgba(0xffffff_24),
                            BorderStyle::default(),
                        ));
                        let knob_d = if active { px(19.) } else { px(17.) };
                        let kx = b.origin.x + px(total_w * f) - knob_d * 0.5;
                        let ky = b.origin.y + (b.size.height - knob_d) * 0.5;
                        let knob = Bounds::new(point(kx, ky), size(knob_d, knob_d));
                        window.paint_quad(quad(
                            knob,
                            knob_d * 0.5,
                            rgb(color_u32(cur_rgb)),
                            px(2.4),
                            rgb(0xffffff),
                            BorderStyle::default(),
                        ));
                    },
                )
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.dragging.set(Some(id));
                    if let Some(frac) = this.frac_from_pos(id, ev.position.x) {
                        this.apply_slider_frac(id, frac, true);
                    }
                    cx.notify();
                }),
            )
            .on_drag(SliderDrag(id), |_, _, _, cx| cx.new(|_| DragGhost))
            .on_drag_move::<SliderDrag>(cx.listener(
                move |this, ev: &DragMoveEvent<SliderDrag>, _, cx| {
                    if ev.drag(cx).0 != id {
                        return;
                    }
                    this.slider_bounds[id as usize].set(ev.bounds);
                    let w = f32::from(ev.bounds.size.width);
                    if w > 1.0 {
                        let frac = ((f32::from(ev.event.position.x)
                            - f32::from(ev.bounds.origin.x))
                            / w)
                            .clamp(0.0, 1.0);
                        this.dragging.set(Some(id));
                        this.apply_slider_frac(id, frac, false);
                        cx.notify();
                    }
                },
            ))
    }

    fn apply_wheel_pos(&mut self, pos: Point<Pixels>, persist: bool) {
        let b = self.wheel_bounds.get();
        let w = f32::from(b.size.width).max(1.0);
        let h = f32::from(b.size.height).max(1.0);
        let cx = f32::from(b.origin.x) + w * 0.5;
        let cy = f32::from(b.origin.y) + h * 0.5;
        let r = (w.min(h) * 0.5) - 4.0;
        if r <= 1.0 {
            return;
        }
        let dx = f32::from(pos.x) - cx;
        let dy = f32::from(pos.y) - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        let sat = (dist / r).clamp(0.0, 1.0);
        let mut hue = dy.atan2(dx) / std::f32::consts::TAU + 0.25; // 0 at top
        if hue < 0.0 {
            hue += 1.0;
        }
        let slot = self.editing_slot.min(1);
        let (_, _, val) = self.picker_hsv[slot];
        self.picker_hsv[slot] = (hue.min(0.9999), sat, val);
        let rgb_val = hsv_to_rgb(hue, sat, val);
        self.mutate_cfg(persist, |c| {
            if slot == 0 {
                c.light_color = rgb_val;
            } else {
                c.light_color2 = rgb_val;
            }
            if c.light_mode == LightMode::Stock {
                c.light_mode = LightMode::Solid;
            }
        });
    }

    /// Interactive HSV color wheel — drag to set hue + saturation.
    fn color_wheel(&self, h: f32, s: f32, v: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let bounds_pre = self.wheel_bounds.clone();
        let bounds_paint = self.wheel_bounds.clone();
        let active = self.wheel_dragging.get();
        let cur = hsv_to_rgb(h, s, v);
        div()
            .id("color-wheel")
            .size(px(168.))
            .flex_shrink_0()
            .cursor_pointer()
            .child(
                canvas(
                    move |b, _, _| {
                        bounds_pre.set(b);
                    },
                    move |b, _, window, _| {
                        bounds_paint.set(b);
                        let cxp = b.center().x;
                        let cyp = b.center().y;
                        let r = (f32::from(b.size.width).min(f32::from(b.size.height)) * 0.5) - 3.0;
                        // Soft outer glow
                        let glow = Bounds::new(
                            point(cxp - px(r + 6.), cyp - px(r + 6.)),
                            size(px((r + 6.) * 2.), px((r + 6.) * 2.)),
                        );
                        window.paint_quad(
                            fill(glow, rgba(0x4f8cff_18)).corner_radii(px(r + 6.)),
                        );
                        // Disc background
                        let disc = Bounds::new(
                            point(cxp - px(r), cyp - px(r)),
                            size(px(r * 2.), px(r * 2.)),
                        );
                        window.paint_quad(fill(disc, rgb(0x0b0e14)).corner_radii(px(r)));
                        // Approximate hue ring with wedges
                        let rings = 6usize;
                        let segs = 24usize;
                        for ri in 0..rings {
                            let t0 = ri as f32 / rings as f32;
                            let t1 = (ri + 1) as f32 / rings as f32;
                            let sat_mid = (t0 + t1) * 0.5;
                            let r0 = r * t0;
                            let r1 = r * t1;
                            for si in 0..segs {
                                let a0 = (si as f32 / segs as f32) * std::f32::consts::TAU
                                    - std::f32::consts::FRAC_PI_2;
                                let a1 = ((si + 1) as f32 / segs as f32) * std::f32::consts::TAU
                                    - std::f32::consts::FRAC_PI_2;
                                let hue = (si as f32 + 0.5) / segs as f32;
                               let rgb_value = hsv_to_rgb(hue, sat_mid, 1.0);
                                // Four corners of annular sector approximated as quad
                                let p = |rad: f32, ang: f32| {
                                    point(cxp + px(rad * ang.cos()), cyp + px(rad * ang.sin()))
                                };
                                let pts = [p(r0, a0), p(r1, a0), p(r1, a1), p(r0, a1)];
                                let mut pb = PathBuilder::fill();
                                pb.move_to(pts[0]);
                                for q in &pts[1..] {
                                    pb.line_to(*q);
                                }
                                pb.close();
                                if let Ok(path) = pb.build() {
                                    window.paint_path(path, rgb(color_u32(rgb_value)));
                                }
                            }
                        }
                        // Rim
                        window.paint_quad(quad(
                            disc,
                            px(r),
                            rgba(0x000000_00),
                            px(1.2),
                            rgba(0xffffff_22),
                            BorderStyle::default(),
                        ));
                        // Selection cursor
                        let ang = h * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                        let rad = s * r;
                        let kx = cxp + px(rad * ang.cos());
                        let ky = cyp + px(rad * ang.sin());
                        let kd = if active { px(16.) } else { px(14.) };
                        let kn = Bounds::new(point(kx - kd * 0.5, ky - kd * 0.5), size(kd, kd));
                        window.paint_quad(quad(
                            kn,
                            kd * 0.5,
                            rgb(color_u32(cur)),
                            px(2.2),
                            rgb(0xffffff),
                            BorderStyle::default(),
                        ));
                    },
                )
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.wheel_dragging.set(true);
                    this.apply_wheel_pos(ev.position, true);
                    cx.notify();
                }),
            )
            .on_drag(WheelDrag, |_, _, _, cx| cx.new(|_| DragGhost))
            .on_drag_move::<WheelDrag>(cx.listener(
                |this, ev: &DragMoveEvent<WheelDrag>, _, cx| {
                    this.wheel_bounds.set(ev.bounds);
                    this.wheel_dragging.set(true);
                    this.apply_wheel_pos(ev.event.position, false);
                    cx.notify();
                },
            ))
    }

    fn stepper_btn(
        &self,
        id: &'static str,
        label: &'static str,
        on_press: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme;
        div()
            .id(id)
            .size(px(26.))
            .flex_shrink_0()
            .rounded(px(6.))
            .bg(t.card_elevated)
            .border_1()
            .border_color(t.border_subtle)
            .hover(|s| s.bg(t.hover_bg).border_color(t.border_strong))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(t.text_primary)
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                on_press(this, cx);
                cx.notify();
            }))
    }

    fn toggle_switch(
        &self,
        id: &'static str,
        on: bool,
        cx: &mut Context<Self>,
        on_toggle: impl Fn(&mut Self) + 'static,
    ) -> impl IntoElement {
        let t = self.theme;
        div()
            .id(id)
            .w(px(38.))
            .h(px(22.))
            .rounded(px(999.))
            .p(px(2.))
            .flex()
            .items_center()
            .when(on, |el| el.justify_end().bg(t.accent))
            .when(!on, |el| {
                el.justify_start()
                    .bg(t.track_bg)
                    .border_1()
                    .border_color(t.border_subtle)
            })
            .cursor_pointer()
            .flex_shrink_0()
            .child(div().size(px(16.)).rounded(px(999.)).bg(rgb(0xffffff)))
            .on_click(cx.listener(move |this, _, _, cx| {
                on_toggle(this);
                cx.notify();
            }))
    }

    fn setting_toggle_row(
        &self,
        id: &'static str,
        label: &'static str,
        detail: &'static str,
        on: bool,
        cx: &mut Context<Self>,
        on_toggle: impl Fn(&mut Self) + 'static,
    ) -> impl IntoElement {
        let t = self.theme;
        div()
            .w_full()
            .min_w(px(0.))
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .py(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .child(label),
                    )
                    .child(div().text_xs().text_color(t.text_muted).child(detail)),
            )
            .child(self.toggle_switch(id, on, cx, on_toggle))
    }

    fn setting_slider_row(
        &self,
        id: SliderId,
        dec_id: &'static str,
        inc_id: &'static str,
        label: &'static str,
        detail: &'static str,
        value_label: String,
        frac: f32,
        on_dec: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        on_inc: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme;
        div()
            .w_full()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .py(px(8.))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.text_primary)
                                    .child(label),
                            )
                            .child(div().text_xs().text_color(t.text_muted).child(detail)),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(t.accent_subtle)
                            .border_1()
                            .border_color(t.accent_border)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.accent)
                            .child(value_label),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.stepper_btn(dec_id, "−", on_dec, cx))
                    .child(self.slider_track(id, frac, t.accent, cx))
                    .child(self.stepper_btn(inc_id, "+", on_inc, cx)),
            )
    }

    fn nav_item(
        &self,
        target: ActiveTab,
        icon: NavIcon,
        label: &'static str,
        badge: Option<String>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme;
        let selected = self.tab == target;
        let icon_color = if selected { t.accent } else { t.text_muted };
        div()
            .id(label)
            .w_full()
            .px_2()
            .py(px(7.5))
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .bg(if selected {
                t.active_bg
            } else {
                rgba(0x000000_00)
            })
            .hover(|s| {
                s.bg(if selected {
                    t.active_bg
                } else {
                    t.hover_bg
                })
            })
            .border_1()
            .border_color(if selected {
                t.border_strong
            } else {
                rgba(0x000000_00)
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .child(
                        div()
                            .w(px(2.5))
                            .h(px(14.))
                            .rounded(px(2.))
                            .bg(if selected {
                                t.accent
                            } else {
                                rgba(0x000000_00)
                            }),
                    )
                    .child(nav_icon(icon, icon_color))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(if selected {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if selected {
                                t.text_primary
                            } else {
                                t.text_secondary
                            })
                            .child(label),
                    ),
            )
            .when_some(badge, |el, text| {
                el.child(
                    div()
                        .px(px(6.))
                        .py(px(1.))
                        .rounded(px(999.))
                        .bg(t.success_subtle)
                        .text_xs()
                        .text_color(t.success)
                        .child(text),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.flush_save();
                this.open_dropdown = OpenDropdown::None;
                this.tab = target;
                this.feedback = None;
                cx.notify();
            }))
    }

    fn render_sidebar(
        &self,
        cx: &mut Context<Self>,
        pad: &PadState,
        status: &Status,
    ) -> impl IntoElement {
        let t = self.theme;
        let running = self.bridge.is_running();
        let fault = matches!(status, Status::Fault(_));
        let home_badge = if pad.connected {
            pad.battery
                .map(|b| format!("{b}%"))
                .or_else(|| Some("Live".into()))
        } else if running {
            Some("…".into())
        } else {
            None
        };
        let live_rgb = light_color(&self.cfg, now_secs()).unwrap_or([79, 140, 255]);
        let brand_accent = rgba(color_rgba(live_rgb, 0xff));

        div()
            .w(px(216.))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .justify_between()
            .bg(t.sidebar_bg)
            .border_r_1()
            .border_color(t.border_subtle)
            .p_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .child(
                        div()
                            .px_1()
                            .pt_1()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(brand_mark(brand_accent))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(t.text_primary)
                                            .child(APP),
                                    )
                                    .child(ps_symbols_strip())
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.text_muted)
                                            .child("Controller companion"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .px_2()
                                    .pb(px(4.))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.text_muted)
                                    .child("WORKSPACE"),
                            )
                            .child(self.nav_item(
                                ActiveTab::Home,
                                NavIcon::Home,
                                "Dashboard",
                                home_badge,
                                cx,
                            ))
                            .child(self.nav_item(
                                ActiveTab::ControllerTest,
                                NavIcon::Gamepad,
                                "Controller test",
                                None,
                                cx,
                            ))
                            .child(self.nav_item(
                                ActiveTab::Settings,
                                NavIcon::Sliders,
                                "Settings",
                                None,
                                cx,
                            ))
                            .child(self.nav_item(
                                ActiveTab::Lightbar,
                                NavIcon::Lightbar,
                                "Lightbar studio",
                                None,
                                cx,
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .px_3()
                            .py(px(10.))
                            .rounded(px(10.))
                            .bg(t.card_bg)
                            .border_1()
                            .border_color(if fault {
                                t.warning_border
                            } else {
                                t.border_subtle
                            })
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.text_muted)
                                            .child("Driver status"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(t.text_secondary)
                                            .child("ViGEmBus"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(999.))
                                    .bg(if fault {
                                        t.warning_subtle
                                    } else {
                                        t.success_subtle
                                    })
                                    .border_1()
                                    .border_color(if fault {
                                        t.warning_border
                                    } else {
                                        rgba(0x000000_00)
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if fault { t.warning } else { t.success })
                                    .child(if fault { "Attention" } else { "Ready" }),
                            ),
                    )
                    .child(
                        div()
                            .id("hide-to-tray")
                            .px_3()
                            .py(px(7.))
                            .rounded(px(8.))
                            .cursor_pointer()
                            .hover(|el| el.bg(t.hover_bg))
                            .text_xs()
                            .text_color(t.text_secondary)
                            .child("Minimize to tray")
                            .on_click(cx.listener(|_, _, _, _| crate::hide_to_tray())),
                    )
                    .child(
                        div()
                            .id("quit-application")
                            .px_3()
                            .py(px(7.))
                            .rounded(px(8.))
                            .cursor_pointer()
                            .hover(|el| el.bg(t.danger_subtle))
                            .text_xs()
                            .text_color(t.text_muted)
                            .child("Quit app")
                            .on_click(cx.listener(|this, _, _, _| {
                                crate::uninstall_minimize_to_tray_hook();
                                this.bridge.stop();
                                flush_config_writes(); std::process::exit(0);
                            })),
                    ),
            )
    }

    fn metric_card(
        &self,
        label: &'static str,
        value: String,
        detail: String,
        bar_frac: Option<(f32, gpui::Rgba)>,
        swatch: Option<[u8; 3]>,
    ) -> impl IntoElement {
        let t = self.theme;
        let is_charging = label == "Battery" && detail == "Charging";
        div()
            .flex_1()
            .min_w(px(170.))
            .rounded(px(12.))
            .bg(t.card_bg)
            .border_1()
            .border_color(t.border_subtle)
            .px_4()
            .py(px(14.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(t.text_secondary).child(label))
                    .child(div().text_xs().text_color(t.text_muted).child(detail)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(label == "Battery", |el| {
                        let pct = bar_frac.map(|(f, _)| f.clamp(0.0, 1.0));
                        let charging = is_charging;
                        el.child(
                            canvas(
                                |_, _, _| {},
                                move |b, _, window, _| {
                                    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                                    let c = b.center();
                                    let t = now_secs();
                                    let pulse = if charging {
                                        0.5 - 0.5 * (t * std::f32::consts::TAU * 0.55).cos()
                                    } else {
                                        0.0
                                    };
                                    if charging {
                                        let halo_pad = 3.0 + pulse * 2.5;
                                        let halo = Bounds::new(
                                            point(c.x - px(13. + halo_pad * 0.5), c.y - px(7. + halo_pad * 0.5)),
                                            size(px(26. + halo_pad), px(14. + halo_pad)),
                                        );
                                        let alpha = (0x18 as f32 + pulse * 0x38 as f32) as u32;
                                        window.paint_quad(
                                            fill(halo, rgba(0x3ddc97_00 | alpha)).corner_radii(px(6.)),
                                        );
                                    }
                                    let body_w = (w - 5.).max(16.);
                                    let body_h = (h - 4.).max(10.);
                                    let body = Bounds::new(
                                        point(c.x - px(body_w * 0.5 + 1.5), c.y - px(body_h * 0.5)),
                                        size(px(body_w), px(body_h)),
                                    );
                                    let rim = if charging {
                                        0x3ddc97
                                    } else {
                                        0x8e9eb8
                                    };
                                    window.paint_quad(quad(
                                        body,
                                        px(2.5),
                                        rgb(0x0a0d14),
                                        px(1.3),
                                        rgb(rim),
                                        BorderStyle::default(),
                                    ));
                                    let cap = Bounds::new(
                                        point(body.origin.x + body.size.width + px(1.2), c.y - px(2.8)),
                                        size(px(2.0), px(5.6)),
                                    );
                                    window.paint_quad(fill(cap, rgb(rim)).corner_radii(px(1.)));
                                    if let Some(frac) = pct {
                                        let fill_col = if charging {
                                            0x3ddc97
                                        } else if frac <= 0.20 {
                                            0xff5d6c
                                        } else if frac <= 0.45 {
                                            0xffc14a
                                        } else {
                                            0x3ddc97
                                        };
                                        let inner_max = (body_w - 4.4).max(2.);
                                        let inner_w = (inner_max * frac).max(2.);
                                        let bar = Bounds::new(
                                            point(body.origin.x + px(2.2), body.origin.y + px(2.2)),
                                            size(px(inner_w), px((body_h - 4.4).max(2.))),
                                        );
                                        let bar_alpha = if charging {
                                            (0xbe as f32 + pulse * 0x41 as f32) as u32
                                        } else {
                                            0xff
                                        };
                                        window.paint_quad(
                                            fill(bar, rgba((fill_col << 8) | bar_alpha)).corner_radii(px(1.1)),
                                        );
                                    }
                                    if charging {
                                        let bolt = [
                                            point(c.x - px(0.6), c.y - px(4.0)),
                                            point(c.x - px(3.0), c.y + px(0.4)),
                                            point(c.x - px(0.8), c.y + px(0.4)),
                                            point(c.x - px(1.8), c.y + px(4.0)),
                                            point(c.x + px(0.8), c.y - px(0.4)),
                                            point(c.x - px(1.4), c.y - px(0.4)),
                                        ];
                                        let mut p = PathBuilder::fill();
                                        p.move_to(bolt[0]);
                                        for q in &bolt[1..] { p.line_to(*q); }
                                        p.close();
                                        if let Ok(path) = p.build() {
                                            window.paint_path(path, rgba(0xf6f8fc_f2));
                                        }
                                    }
                                },
                            )
                            .w(px(28.))
                            .h(px(16.))
                            .flex_shrink_0(),
                        )
                    })
                    .when_some(swatch, |el, c| {
                        el.child(
                            div()
                                .size(px(12.))
                                .rounded(px(999.))
                                .bg(rgb(color_u32(c)))
                                .border_1()
                                .border_color(rgba(0xffffff_50)),
                        )
                    })
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child(value),
                    ),
            )
            .when_some(bar_frac, |el, (frac, col)| {
                let f = frac.clamp(0.0, 1.0);
                el.child(
                    div()
                        .w_full()
                        .h(px(4.))
                        .rounded(px(999.))
                        .bg(t.track_bg)
                        .child(
                            div()
                                .h_full()
                                .w(gpui::relative(f))
                                .rounded(px(999.))
                                .bg(col),
                        ),
                )
            })
    }

    fn action_button(&self, running: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        div()
            .id("toggle-bridge")
            .px(px(16.))
            .py(px(9.))
            .rounded(px(9.))
            .cursor_pointer()
            .border_1()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .when(running, |el| {
                el.bg(t.danger_subtle)
                    .border_color(t.danger_border)
                    .text_color(t.danger_text)
                    .hover(|s| s.bg(rgba(0xff5d6c_28)))
            })
            .when(!running, |el| {
                el.bg(t.accent)
                    .border_color(t.accent)
                    .text_color(rgb(0xffffff))
                    .hover(|s| s.opacity(0.92))
            })
            .child(if running {
                "Stop bridge"
            } else {
                "Start bridge"
            })
            .on_click(cx.listener(|this, _, _, cx| {
                if this.bridge.is_running() {
                    this.bridge.stop();
                } else {
                    this.bridge.start();
                }
                cx.notify();
            }))
    }

    fn chip(&self, label: &'static str, value: String) -> impl IntoElement {
        let t = self.theme;
        div()
            .px(px(9.))
            .py(px(4.))
            .rounded(px(7.))
            .bg(t.card_elevated)
            .border_1()
            .border_color(t.border_subtle)
            .flex()
            .items_center()
            .gap(px(5.))
            .child(div().text_xs().text_color(t.text_muted).child(label))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.text_primary)
                    .child(value),
            )
    }

}

impl Render for HomeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.bridge.status();
        let pad = self.bridge.snapshot();
        let t = self.theme;
        if !self.update_checked {
            self.check_for_update(cx);
        }
        if !window.is_maximized() {
            let v = window.viewport_size();
            note_window_size(f32::from(v.width), f32::from(v.height));
        }

        // Redraw the tester in step with the monitor's refresh. A millisecond timer
        // drifts against it (and is coarse on Windows), which makes sticks stutter.
        if self.tab == ActiveTab::ControllerTest
            && pad.connected
            && self.recently_moved(&pad)
            && crate::APP_VISIBLE.load(Ordering::Acquire)
        {
            window.request_animation_frame();
        }

        let content = match self.tab {
            ActiveTab::Home => self.render_home(&pad, &status, cx).into_any_element(),
            ActiveTab::ControllerTest => self.render_test(&pad, &status).into_any_element(),
            ActiveTab::Settings => self.render_settings(window, cx).into_any_element(),
            ActiveTab::Lightbar => self.render_lightbar(cx).into_any_element(),
        };

        div()
            .id("app-root")
            .size_full()
            .relative()
            .flex()
            .bg(t.canvas_bg)
            .font_family("Segoe UI")
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if this.wheel_dragging.get() {
                    this.apply_wheel_pos(ev.position, false);
                    cx.notify();
                    return;
                }
                if let Some(id) = this.dragging.get() {
                    if let Some(frac) = this.frac_from_pos(id, ev.position.x) {
                        this.apply_slider_frac(id, frac, false);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    let was_slider = this.dragging.take().is_some();
                    let was_wheel = this.wheel_dragging.take();
                    if was_slider || was_wheel {
                        this.flush_save();
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    let was_slider = this.dragging.take().is_some();
                    let was_wheel = this.wheel_dragging.take();
                    if was_slider || was_wheel {
                        this.flush_save();
                        cx.notify();
                    }
                }),
            )
            .on_drop::<SliderDrag>(cx.listener(|this, _: &SliderDrag, _, cx| {
                this.dragging.take();
                this.flush_save();
                cx.notify();
            }))
            .on_drop::<WheelDrag>(cx.listener(|this, _: &WheelDrag, _, cx| {
                this.wheel_dragging.take();
                this.flush_save();
                cx.notify();
            }))
            .child(self.render_sidebar(cx, &pad, &status))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .overflow_hidden()
                    .p_4()
                    .child(content),
            )
    }
}
