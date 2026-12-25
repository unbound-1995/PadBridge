// Controller bridge, unchanged from the egui app.
use hidapi::{HidApi, HidDevice};
use std::ffi::{CStr, CString};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        atomic::AtomicU64,
        mpsc::{self, Receiver},
        Arc, Mutex, RwLock,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use vigem_client::{Client, TargetId, XButtons, XGamepad, Xbox360Wired};

pub const APP: &str = "PadBridge";
const SONY_VID: u16 = 0x054C;
const DS4_PIDS: [u16; 3] = [0x05C4, 0x09CC, 0x0BA0];
pub const MAX_DEADZONE: u8 = 40;
pub mod btn {
    pub const SQUARE: u32 = 1 << 0;
    pub const CROSS: u32 = 1 << 1;
    pub const CIRCLE: u32 = 1 << 2;
    pub const TRIANGLE: u32 = 1 << 3;
    pub const L1: u32 = 1 << 4;
    pub const R1: u32 = 1 << 5;
    pub const SHARE: u32 = 1 << 6;
    pub const OPTIONS: u32 = 1 << 7;
    pub const L3: u32 = 1 << 8;
    pub const R3: u32 = 1 << 9;
    pub const PS: u32 = 1 << 10;
    pub const TOUCHPAD: u32 = 1 << 11;
    pub const UP: u32 = 1 << 12;
    pub const DOWN: u32 = 1 << 13;
    pub const LEFT: u32 = 1 << 14;
    pub const RIGHT: u32 = 1 << 15;

    /// D-pad hat value (0 = up, clockwise, 8 = neutral) to direction bits.
    pub fn hat(hat: u8) -> u32 {
        match hat {
            0 => UP, 1 => UP | RIGHT, 2 => RIGHT, 3 => DOWN | RIGHT,
            4 => DOWN, 5 => DOWN | LEFT, 6 => LEFT, 7 => UP | LEFT,
            _ => 0,
        }
    }
}

/// Bridge state shown in the UI. Typed instead of a free-form string so the UI
/// never has to guess from message text, and faults can be shown prominently.
#[derive(Clone, PartialEq)]
pub enum Status { Stopped, Starting, Waiting, Connected, Disconnected, Fault(String) }
impl Status {
    pub fn label(&self) -> String {
        match self {
            Status::Stopped => "Bridge stopped".into(),
            Status::Starting => "Starting bridge…".into(),
            Status::Waiting => "Waiting for DualShock 4…".into(),
            Status::Connected => "DualShock 4 connected".into(),
            Status::Disconnected => "Controller disconnected".into(),
            Status::Fault(m) => m.clone(),
        }
    }
    pub fn color(&self) -> u32 {
        match self { Status::Connected => 0x60DAAE, Status::Fault(_) => 0xFFBE5C, _ => 0x8B9DB7 }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    left_deadzone: u8,
    right_deadzone: u8,
    trigger_deadzone: u8,
    swap_sticks: bool,
    invert_left_y: bool,
    invert_right_y: bool,
    swap_ab_xy: bool,
    touchpad: String,
    auto_start: bool,
    run_at_startup: bool,
    to_tray: bool,
    hide_controller: bool,
    /// This build turns hiding on once (see `load_config`). Absent in older
    /// settings files, so it must read as false there (field-level default,
    /// not the struct default).
    #[serde(default)]
    hidhide_default_applied: bool,
    light_mode: LightMode,
    light_color: [u8; 3],
    light_color2: [u8; 3],
    light_speed: u8,
    light_brightness: u8,
    active_profile: String,
    button_map: BTreeMap<String, String>,
}

/// What the light bar does. `Stock` leaves it alone (the controller's own color).
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LightMode { #[default] Stock, Solid, Rainbow, Breathe, Fade }
impl LightMode {
    pub const ALL: [LightMode; 5] = [LightMode::Stock, LightMode::Solid, LightMode::Rainbow, LightMode::Breathe, LightMode::Fade];
    pub fn label(self) -> &'static str {
        match self { LightMode::Stock => "Default", LightMode::Solid => "Solid", LightMode::Rainbow => "Rainbow", LightMode::Breathe => "Breathe", LightMode::Fade => "Fade" }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            LightMode::Stock => "Leave the light bar as the controller sets it.",
            LightMode::Solid => "One steady color of your choice.",
            LightMode::Rainbow => "Cycles smoothly through every hue.",
            LightMode::Breathe => "Your color slowly swells and dims.",
            LightMode::Fade => "Transitions back and forth between two colors.",
        }
    }
    pub fn animated(self) -> bool { matches!(self, LightMode::Rainbow | LightMode::Breathe | LightMode::Fade) }
}
impl Config {
    pub const TOUCHPAD_OPTIONS: [&'static str; 4] = ["None", "Back", "Start", "Guide"];
    pub const XBOX_TARGETS: [&'static str; 16] = [
        "None", "A", "B", "X", "Y", "LB", "RB", "Back", "Start",
        "LS", "RS", "Guide", "D-Up", "D-Down", "D-Left", "D-Right",
    ];
    pub const DS4_KEYS: [&'static str; 16] = [
        "cross", "circle", "square", "triangle", "l1", "r1", "l3", "r3",
        "share", "options", "ps", "touchpad", "up", "down", "left", "right",
    ];

    pub fn xbox_bit(target: &str) -> u16 {
        match target {
            "A" => 0x1000,
            "B" => 0x2000,
            "X" => 0x4000,
            "Y" => 0x8000,
            "LB" => 0x0100,
            "RB" => 0x0200,
            "Back" => 0x0020,
            "Start" => 0x0010,
            "LS" => 0x0040,
            "RS" => 0x0080,
            "Guide" => 0x0400,
            "D-Up" => 0x0001,
            "D-Down" => 0x0002,
            "D-Left" => 0x0004,
            "D-Right" => 0x0008,
            _ => 0,
        }
    }

    pub fn default_target<'a>(&'a self, key: &str) -> &'a str {
        match key {
            "cross" => if self.swap_ab_xy { "B" } else { "A" },
            "circle" => if self.swap_ab_xy { "A" } else { "B" },
            "square" => if self.swap_ab_xy { "Y" } else { "X" },
            "triangle" => if self.swap_ab_xy { "X" } else { "Y" },
            "l1" => "LB",
            "r1" => "RB",
            "l3" => "LS",
            "r3" => "RS",
            "share" => "Back",
            "options" => "Start",
            "ps" => "Guide",
            "touchpad" => self.touchpad.as_str(),
            "up" => "D-Up",
            "down" => "D-Down",
            "left" => "D-Left",
            "right" => "D-Right",
            _ => "None",
        }
    }

    pub fn resolved_target<'a>(&'a self, key: &str) -> &'a str {
        self.button_map
            .get(key)
            .map(String::as_str)
            .unwrap_or_else(|| self.default_target(key))
    }

    pub fn set_button_override(&mut self, key: &str, target: &str) {
        if !Self::DS4_KEYS.contains(&key) { return; }
        if target == "Default" {
            self.button_map.remove(key);
        } else if Self::XBOX_TARGETS.contains(&target) {
            self.button_map.insert(key.to_string(), target.to_string());
        }
    }

    pub fn clear_button_overrides(&mut self) {
        self.button_map.clear();
    }

    pub fn export_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        serde_json::from_str::<Config>(raw)
            .map(Config::sanitized)
            .map_err(|e| format!("Invalid profile JSON: {e}"))
    }

    /// Clamp values that may have come from a hand-edited or corrupt config file.
    /// A deadzone of 100 would otherwise divide by zero in the stick maths.
    pub fn sanitized(mut self) -> Self {
        self.left_deadzone = self.left_deadzone.min(MAX_DEADZONE);
        self.right_deadzone = self.right_deadzone.min(MAX_DEADZONE);
        self.trigger_deadzone = self.trigger_deadzone.min(MAX_DEADZONE);
        self.light_speed = self.light_speed.clamp(1, 100);
        self.light_brightness = self.light_brightness.min(100);
        if !Self::TOUCHPAD_OPTIONS.contains(&self.touchpad.as_str()) { self.touchpad = "None".into(); }
        self.active_profile = sanitize_profile_name(&self.active_profile)
            .unwrap_or_else(|| "Default".into());
        self.button_map.retain(|k, v| {
            Self::DS4_KEYS.contains(&k.as_str()) && Self::XBOX_TARGETS.contains(&v.as_str())
        });
        self
    }
}
impl Default for Config {
    fn default() -> Self {
        Self {
            left_deadzone: 8,
            right_deadzone: 8,
            trigger_deadzone: 3,
            swap_sticks: false,
            invert_left_y: false,
            invert_right_y: false,
            swap_ab_xy: false,
            touchpad: "None".into(),
            auto_start: true,
            run_at_startup: false,
            to_tray: true,
            // On by default: the DS4 is hidden while the virtual Xbox 360 controller runs.
            hide_controller: true,
            hidhide_default_applied: true,
            light_mode: LightMode::Stock,
            light_color: [0, 110, 255],
            light_color2: [255, 40, 200],
            light_speed: 40,
            light_brightness: 100,
            active_profile: "Default".into(),
            button_map: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Default, PartialEq)]
pub struct PadState {
    lx: f32,
    ly: f32,
    rx: f32,
    ry: f32,
    l2: f32,
    r2: f32,
    buttons: u32,
    connected: bool,
    battery: Option<u8>,
    charging: bool,
    usb: bool,
    rate_hz: u32,
    delay_us: u32,
}

pub struct Bridge {
    cfg: Arc<RwLock<Config>>,
    cfg_version: Arc<AtomicU64>,
    latest: Arc<RwLock<PadState>>,
    status: Arc<RwLock<Status>>,
    running: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
}
impl Bridge {
    pub fn new(cfg: Config) -> Self {
        Self {
            cfg: Arc::new(RwLock::new(cfg)),
            cfg_version: Arc::new(AtomicU64::new(1)),
            latest: Arc::new(RwLock::new(PadState::default())),
            status: Arc::new(RwLock::new(Status::Stopped)),
            running: Arc::new(AtomicBool::new(false)),
            worker: Mutex::new(None),
        }
    }
    pub fn start(&self) {
        if self.running.swap(true, Ordering::AcqRel) { return; }
        let cfg = self.cfg.clone();
        let cfg_version = self.cfg_version.clone();
        let latest = self.latest.clone();
        let status = self.status.clone();
        let running = self.running.clone();
        set_status(&status, Status::Starting);
        let handle = thread::Builder::new().name("ds4-bridge".into()).spawn(move || {
            bridge_worker(cfg, cfg_version, latest, status, running);
        });
        if let Ok(mut slot) = self.worker.lock() { *slot = handle.ok(); }
    }
    pub fn config(&self) -> Config {
        self.cfg.read().ok().map(|c| c.clone()).unwrap_or_default()
    }
    pub fn update_config(&self, f: impl FnOnce(&mut Config)) -> Config {
        let updated = if let Ok(mut c) = self.cfg.write() {
            f(&mut c);
            let sanitized = c.clone().sanitized();
            *c = sanitized.clone();
            self.cfg_version.fetch_add(1, Ordering::Release);
            sanitized
        } else {
            Config::default()
        };
        save_config(&updated);
        updated
    }
    pub fn save_as_profile(&self, name: &str) -> Result<String, String> {
        let mut snap = self.config();
        let saved_name = save_profile(name, &snap)?;
        snap.active_profile = saved_name.clone();
        self.update_config(|c| c.active_profile = saved_name.clone());
        Ok(saved_name)
    }

    pub fn apply_profile(&self, name: &str) -> Result<Config, String> {
        let mut loaded = load_profile(name)?;
        loaded.active_profile = sanitize_profile_name(name).unwrap_or_else(|| "Default".into());
        if let Ok(mut c) = self.cfg.write() {
            loaded.hide_controller = c.hide_controller;
            loaded.hidhide_default_applied = c.hidhide_default_applied;
            *c = loaded.clone();
            self.cfg_version.fetch_add(1, Ordering::Release);
        }
        save_config(&loaded);
        Ok(loaded)
    }

    pub fn reset_config(&self) -> Config {
        let defaults = Config::default();
        if let Ok(mut c) = self.cfg.write() {
            *c = defaults.clone();
            self.cfg_version.fetch_add(1, Ordering::Release);
        }
        save_config(&defaults);
        defaults
    }
    pub fn stop(&self) {
        self.running.store(false, Ordering::Release);
        if let Ok(mut slot) = self.worker.lock() {
            if let Some(handle) = slot.take() { let _ = handle.join(); }
        }
        if let Ok(mut state) = self.latest.write() { *state = PadState::default(); }
        set_status(&self.status, Status::Stopped);
    }

    // During application exit, signal the worker and detach instead of waiting
    // for HID/ViGEm teardown. The OS will reclaim the worker if it is still
    // finishing as the process exits; normal user-initiated Stop still joins.
    pub fn request_stop_for_exit(&self) {
        self.running.store(false, Ordering::Release);
        if let Ok(mut slot) = self.worker.lock() {
            let _ = slot.take(); // Dropping JoinHandle detaches; does not block.
        }
    }
    pub fn is_running(&self) -> bool { self.running.load(Ordering::Acquire) }
    pub fn snapshot(&self) -> PadState { self.latest.read().map(|s| s.clone()).unwrap_or_default() }
    pub fn status(&self) -> Status { self.status.read().map(|s| s.clone()).unwrap_or(Status::Fault("Status unavailable".into())) }
}
impl Drop for Bridge { fn drop(&mut self) { self.stop(); } }

pub static OTHER_VIRTUAL: AtomicBool = AtomicBool::new(false);

/// How the DS4 is currently hidden from games (shown on the dashboard).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HideState {
    /// Hiding is off, or no controller is connected.
    Off,
    /// HidHide is hiding the DS4 from other programs.
    HidHide,
    /// Hiding is on, but HidHide is not hiding the controller.
    Failed,
}
pub static HIDE_STATE: AtomicU8 = AtomicU8::new(0);
pub fn hide_state() -> HideState {
    match HIDE_STATE.load(Ordering::Acquire) {
        2 => HideState::HidHide,
        3 => HideState::Failed,
        _ => HideState::Off,
    }
}
fn set_hide_state(state: HideState) {
    let v = match state { HideState::Off => 0, HideState::HidHide => 2, HideState::Failed => 3 };
    HIDE_STATE.store(v, Ordering::Release);
}

/// Starts the light bar writer thread on the writer handle.
fn spawn_light_writer(out: HidDevice) -> (mpsc::SyncSender<([u8; 3], bool)>, JoinHandle<()>) {
    let (tx, rx) = mpsc::sync_channel::<([u8; 3], bool)>(1);
    let handle = thread::spawn(move || {
        while let Ok((rgb, usb)) = rx.recv() {
            if usb { let _ = out.write(&lightbar_report_usb(rgb)); }
            else { let _ = out.write(&lightbar_report_bt(rgb)); }
        }
    });
    (tx, handle)
}

/// Stops the light bar thread and waits for it, so its handle is closed
/// before the controller is opened again.
fn stop_light_writer(
    tx: &mut Option<mpsc::SyncSender<([u8; 3], bool)>>,
    thread: &mut Option<JoinHandle<()>>,
) {
    *tx = None;
    if let Some(handle) = thread.take() { let _ = handle.join(); }
}

/// Applies the hide setting for the open controller and records the result.
/// HidHide is the hiding method. The controller itself is opened normally.
fn apply_hiding(hide: bool) {
    if !hide { hidhide::restore(); set_hide_state(HideState::Off); return; }
    if hidhide::installed() { hidhide::engage(); }
    set_hide_state(if hidhide::HIDING.load(Ordering::Acquire) {
        HideState::HidHide
    } else {
        HideState::Failed
    });
}

fn bridge_worker(cfg: Arc<RwLock<Config>>, cfg_version: Arc<AtomicU64>, latest: Arc<RwLock<PadState>>, status: Arc<RwLock<Status>>, running: Arc<AtomicBool>) {
    let fail = |msg: String| { set_status(&status, Status::Fault(msg)); running.store(false, Ordering::Release); };
    let client = match Client::connect() {
        Ok(c) => c,
        Err(e) => { fail(format!("ViGEmBus driver unavailable ({e}). Install it, then press Start.")); return; }
    };
    let mut target = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
    if let Err(e) = target.plugin().and_then(|_| target.wait_ready()) {
        fail(format!("Could not create the virtual controller ({e})."));
        return;
    }
    let mut api = match HidApi::new() {
        Ok(api) => api,
        Err(e) => { let _ = target.unplug(); fail(format!("HID initialization failed ({e}).")); return; }
    };
    let mut device: Option<HidDevice> = None;
    let mut light_thread: Option<JoinHandle<()>> = None;
    let mut last_scan = Instant::now() - Duration::from_secs(2);
    let mut buffer = [0u8; 78];
    let mut rate_count = 0u32;
    let mut rate_clock = Instant::now();
    let mut rate_hz = 0u32;
    let mut update_failed = false;
    let mut light_last: Option<[u8; 3]> = None;
    let mut light_sent = Instant::now();
    let mut light_controlling = false;
    // Light bar writes can block (especially over Bluetooth), so they get their own thread.
    let mut light_tx: Option<mpsc::SyncSender<([u8; 3], bool)>> = None;
    let mut delay_peak = 0u128;
    let mut delay_us = 0u32;
    let mut last_report = Instant::now();
    let mut released = false;
    let mut warned_low = false;
    let mut flash_until = Instant::now();
    let mut settings_ver = u64::MAX;
    let mut settings = Config::default();
    let mut cached_btn_bits = [0u16; 16];
    let mut last_published = PadState::default();
    let mut last_pub_time = Instant::now();
    // Keep input forwarding prompt when a game is loading the CPU.
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
    set_status(&status, Status::Waiting);
    while running.load(Ordering::Acquire) {
        if device.is_none() && last_scan.elapsed() >= Duration::from_millis(650) {
            last_scan = Instant::now();
            let _ = api.refresh_devices();
            let mut candidates: Vec<_> = api.device_list()
                .filter(|d| d.vendor_id() == SONY_VID && DS4_PIDS.contains(&d.product_id()))
                .collect();
            candidates.sort_by_key(|d| !(d.usage_page() == 0x01 && d.usage() == 0x05));
            stop_light_writer(&mut light_tx, &mut light_thread);
            let hide = cfg.read().is_ok_and(|c| c.hide_controller);
            for info in candidates {
                if let Ok(dev) = api.open_path(info.path()) {
                    // Reading feature report 0x02 switches a Bluetooth pad from the
                    // short 0x01 report to the full 0x11 report.
                    let mut feature = [0u8; 37]; feature[0] = 0x02;
                    let _ = dev.get_feature_report(&mut feature);
                    light_tx = api.open_path(info.path()).ok().map(|out| {
                        let (tx, thread) = spawn_light_writer(out);
                        light_thread = Some(thread);
                        tx
                    });
                    apply_hiding(hide);
                    device = Some(dev);
                    let other = api.device_list().any(|d| d.product_string().is_some_and(|n| n.to_ascii_uppercase().contains("VIIPER")));
                    OTHER_VIRTUAL.store(other, Ordering::Release);
                    break;
                }
            }
            set_status(&status, if device.is_some() { Status::Connected } else { Status::Waiting });
            rate_count = 0; rate_clock = Instant::now(); rate_hz = 0;
            light_last = None; light_controlling = false; // re-send the color to a (re)connected pad
        }
        let Some(dev) = device.as_mut() else {
            // No controller: sleep up to 200 ms (was 40 ms), but wake in time for
            // the next scan so reconnects are still found about every 650 ms, and
            // check Stop every 50 ms so Stop returns promptly.
            let until_scan = Duration::from_millis(650).saturating_sub(last_scan.elapsed());
            let nap_until = Instant::now() + until_scan.min(Duration::from_millis(200));
            while running.load(Ordering::Acquire) {
                let left = nap_until.saturating_duration_since(Instant::now());
                if left.is_zero() { break; }
                thread::sleep(left.min(Duration::from_millis(50)));
            }
            continue;
        };
        let count = match dev.read_timeout(&mut buffer, 12) {
            Ok(n) => n,
            Err(_) => {
                device = None;
                stop_light_writer(&mut light_tx, &mut light_thread);
                set_hide_state(HideState::Off);
                set_status(&status, Status::Disconnected);
                if let Ok(mut s) = latest.write() { *s = PadState::default(); }
                let _ = target.update(&XGamepad::default());
                continue;
            }
        };
        // A link can go quiet without reporting an error. After half a second,
        // let go of everything so a button or stick can't stay held in a game.
        let parsed = if count == 0 { None } else { parse_ds4(&buffer[..count]) };
        let Some(raw) = parsed else {
            if !released && last_report.elapsed() >= Duration::from_millis(500) {
                released = true;
                let _ = target.update(&XGamepad::default());
                last_published = PadState { connected: true, battery: last_published.battery, charging: last_published.charging, usb: last_published.usb, ..PadState::default() };
                if let Ok(mut s) = latest.write() { *s = last_published.clone(); }
            }
            continue;
        };
        let arrived = Instant::now();
        last_report = arrived;
        released = false;
        // Refresh cached config only when the UI bumps cfg_version — zero locks
        // and zero heap allocations on the 250 Hz hot path.
        let cur_ver = cfg_version.load(Ordering::Acquire);
        if cur_ver != settings_ver {
            let was_hiding = settings.hide_controller;
            if let Ok(c) = cfg.read() { settings = c.clone(); }
            // (Skipped on the first refresh, which only loads the settings.)
            if settings_ver != u64::MAX && settings.hide_controller != was_hiding {
                // Hiding is HidHide only, so the open controller does not need
                // to be reopened when the setting changes.
                apply_hiding(settings.hide_controller);
            }
            for (i, key) in Config::DS4_KEYS.iter().enumerate() {
                cached_btn_bits[i] = Config::xbox_bit(settings.resolved_target(key));
            }
            settings_ver = cur_ver;
        }
        // Light bar: at most ~25 updates/s, plus a 1.5 s keep-alive since the pad
        // reverts to its own color after some events. Switching back to "Default"
        // sends the standard player-1 blue once, then stops touching the light.
        if light_sent.elapsed() >= Duration::from_millis(40) {
            // Low battery: blink the light bar red for 5 s, once per discharge.
            let low = !raw.charging && raw.battery.is_some_and(|b| b <= 15);
            if low && !warned_low { warned_low = true; flash_until = Instant::now() + Duration::from_secs(5); }
            if raw.charging || raw.battery.is_some_and(|b| b >= 30) { warned_low = false; }
            let want = match flash_until.checked_duration_since(Instant::now()) {
                Some(left) => Some(if left.as_millis() / 400 % 2 == 0 { [255, 0, 0] } else { [0, 0, 0] }),
                None => light_color(&settings, now_secs()),
            };
            let send = match (want, light_controlling) { (Some(c), _) => Some(c), (None, true) => Some([0, 0, 64]), _ => None };
            if let Some(rgb) = send {
                if light_last != Some(rgb) || light_sent.elapsed() >= Duration::from_millis(1500) {
                    // A full queue means a write is still in flight: retry next time.
                    if light_tx.as_ref().is_some_and(|tx| tx.try_send((rgb, raw.usb)).is_ok()) {
                        light_last = Some(rgb);
                        light_sent = Instant::now();
                    }
                }
                light_controlling = want.is_some();
            }
        }
        rate_count += 1;
        let elapsed = rate_clock.elapsed();
        if elapsed >= Duration::from_millis(500) { rate_hz = (rate_count as f32 / elapsed.as_secs_f32()).round() as u32; rate_count = 0; rate_clock = Instant::now(); delay_us = delay_peak as u32; delay_peak = 0; }
        let (mut lx, mut ly) = stick(raw.lx, raw.ly, settings.left_deadzone as f32 / 100.0, settings.invert_left_y);
        let (mut rx, mut ry) = stick(raw.rx, raw.ry, settings.right_deadzone as f32 / 100.0, settings.invert_right_y);
        if settings.swap_sticks { std::mem::swap(&mut lx, &mut rx); std::mem::swap(&mut ly, &mut ry); }
        let l2 = trigger(raw.l2, settings.trigger_deadzone as f32 / 100.0);
        let r2 = trigger(raw.r2, settings.trigger_deadzone as f32 / 100.0);
        let gamepad = XGamepad {
            buttons: XButtons(map_buttons_fast(raw.buttons | btn::hat(raw.hat), &cached_btn_bits)),
            left_trigger: (l2 * 255.0).round() as u8,
            right_trigger: (r2 * 255.0).round() as u8,
            thumb_lx: (lx * 32767.0).round() as i16,
            thumb_ly: (ly * 32767.0).round() as i16,
            thumb_rx: (rx * 32767.0).round() as i16,
            thumb_ry: (ry * 32767.0).round() as i16,
        };
        // Only touch the status lock when the outcome changes (not 250x per second),
        // and recover the message once updates succeed again.
        let updated = target.update(&gamepad);
        delay_peak = delay_peak.max(arrived.elapsed().as_micros());
        match updated {
            Err(_) if !update_failed => { update_failed = true; set_status(&status, Status::Fault("Virtual controller update failed.".into())); }
            Ok(_) if update_failed => { update_failed = false; set_status(&status, Status::Connected); }
            _ => {}
        }
        let buttons = raw.buttons | btn::hat(raw.hat);
        let next_state = PadState { lx, ly, rx, ry, l2, r2, buttons, connected: true, battery: raw.battery, charging: raw.charging, usb: raw.usb, rate_hz, delay_us };
        if next_state != last_published || last_pub_time.elapsed() >= Duration::from_millis(250) {
            if let Ok(mut s) = latest.write() {
                *s = next_state.clone();
            }
            last_published = next_state;
            last_pub_time = Instant::now();
        }
    }
    let _ = target.update(&XGamepad::default());
    let _ = target.unplug();
    drop(device);
    stop_light_writer(&mut light_tx, &mut light_thread);
    set_hide_state(HideState::Off);
    hidhide::restore();
    set_status(&status, Status::Stopped);
}
fn set_status(status: &RwLock<Status>, value: Status) { if let Ok(mut s) = status.write() { if *s != value { *s = value; } } }

// ───────────────────────────── light bar ─────────────────────────────
/// Shared clock so the on-screen preview and the real light bar run in step.
pub fn now_secs() -> f32 {
    static EPOCH: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    EPOCH.get_or_init(Instant::now).elapsed().as_secs_f32()
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let (s, v) = (s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let (i, f) = (h.floor(), h - h.floor());
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as i32 % 6 { 0 => (v, t, p), 1 => (q, v, p), 2 => (p, v, t), 3 => (p, q, v), 4 => (t, p, v), _ => (v, p, q) };
    [(r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8]
}
/// Returns (hue 0..1, saturation 0..1, value 0..1).
pub fn rgb_to_hsv(c: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let h = if d == 0.0 { 0.0 } else if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 } / 6.0;
    (h, if max == 0.0 { 0.0 } else { d / max }, max)
}
fn mix_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)).round() as u8;
    [l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2])]
}
fn scale_rgb(c: [u8; 3], k: f32) -> [u8; 3] { let k = k.clamp(0.0, 1.0); [(c[0] as f32 * k).round() as u8, (c[1] as f32 * k).round() as u8, (c[2] as f32 * k).round() as u8] }

/// The color the light bar should show `t` seconds in, or `None` to leave it alone.
pub fn light_color(c: &Config, t: f32) -> Option<[u8; 3]> {
    let speed = c.light_speed.clamp(1, 100) as f32;
    let wave = |cycles_per_s: f32| 0.5 - 0.5 * (std::f32::consts::TAU * t * cycles_per_s).cos(); // 0..1, starts at 0
    let base = match c.light_mode {
        LightMode::Stock => return None,
        LightMode::Solid => c.light_color,
        LightMode::Rainbow => hsv_to_rgb(t * (0.05 + speed * 0.0045), 1.0, 1.0),
        LightMode::Breathe => { let k = wave(0.12 + speed * 0.011); scale_rgb(c.light_color, 0.06 + 0.94 * k * k * (3.0 - 2.0 * k)) }
        LightMode::Fade => { let k = wave(0.05 + speed * 0.005); mix_rgb(c.light_color, c.light_color2, k * k * (3.0 - 2.0 * k)) }
    };
    Some(scale_rgb(base, c.light_brightness.min(100) as f32 / 100.0))
}

fn crc32_table() -> &'static [u32; 256] {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for i in 0..256 {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
            t[i] = c;
        }
        t
    })
}
fn crc32(data: &[u8], seed: u32) -> u32 {
    let table = crc32_table();
    let mut crc = !seed;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}
/// Stack-allocated DualShock 4 output reports (zero heap allocations on the hot path).
fn lightbar_report_usb(rgb: [u8; 3]) -> [u8; 32] {
    let mut r = [0u8; 32];
    r[0] = 0x05; r[1] = 0x07; // flags: rumble | light bar | flash
    r[6..9].copy_from_slice(&rgb);
    r
}
fn lightbar_report_bt(rgb: [u8; 3]) -> [u8; 78] {
    let mut r = [0u8; 78];
    r[0] = 0x11; r[1] = 0xC4; r[2] = 0xA0; r[3] = 0x07;
    r[8..11].copy_from_slice(&rgb);
    let crc = crc32(&r[..74], crc32(&[0xA2], 0));
    r[74..78].copy_from_slice(&crc.to_le_bytes());
    r
}

struct RawState { lx:u8, ly:u8, rx:u8, ry:u8, l2:u8, r2:u8, hat:u8, buttons:u32, battery:Option<u8>, charging:bool, usb:bool }
fn parse_ds4(data: &[u8]) -> Option<RawState> {
    // Report 0x01 (USB, or short Bluetooth) has the payload at offset 1; the full
    // Bluetooth report 0x11 has it at offset 3.
    let o = match data.first()? { 0x01 if data.len() >= 10 => 1, 0x11 if data.len() >= 12 => 3, _ => return None };
    let b0 = *data.get(o+4)?; let b1 = *data.get(o+5)?; let b2 = *data.get(o+6)?;
    let mut buttons = 0u32;
    for (bit, flag) in [(0x10, btn::SQUARE), (0x20, btn::CROSS), (0x40, btn::CIRCLE), (0x80, btn::TRIANGLE)] { if b0 & bit != 0 { buttons |= flag; } }
    for (bit, flag) in [(0x01, btn::L1), (0x02, btn::R1), (0x10, btn::SHARE), (0x20, btn::OPTIONS), (0x40, btn::L3), (0x80, btn::R3)] { if b1 & bit != 0 { buttons |= flag; } }
    if b2 & 0x01 != 0 { buttons |= btn::PS; }
    if b2 & 0x02 != 0 { buttons |= btn::TOUCHPAD; }
    // Status byte: low nibble = battery level, bit 4 = USB cable attached.
    let (battery,charging)=match data.get(o+29){
        Some(&b)=>{let level=(b&0x0F) as u32;let cable=b&0x10!=0;let max=if cable{11}else{8};(Some((level*100/max).min(100) as u8),cable)}
        None=>(None,false),
    };
    let usb=data[0]==0x01 && data.len()>=64;
    Some(RawState { lx:*data.get(o)?,ly:*data.get(o+1)?,rx:*data.get(o+2)?,ry:*data.get(o+3)?,hat:b0&0x0f,l2:*data.get(o+7)?,r2:*data.get(o+8)?,buttons,battery,charging,usb })
}
fn stick(x:u8,y:u8,dz:f32,invert:bool)->(f32,f32){
    let mut x=(x as f32-128.0)/127.0; let mut y=-(y as f32-128.0)/127.0; if invert {y=-y;}
    let m=(x*x+y*y).sqrt(); if m<=dz || m==0.0{return(0.0,0.0)}
    let scale=((m-dz)/(1.0-dz)).min(1.0)/m; x*=scale;y*=scale;(x,y)
}
fn trigger(raw:u8,dz:f32)->f32{let v=raw as f32/255.0;if v<=dz{0.0}else{((v-dz)/(1.0-dz)).min(1.0)}}
#[inline(always)]
fn map_buttons_fast(pressed: u32, cached_bits: &[u16; 16]) -> u16 {
    if pressed == 0 {
        return 0;
    }
    let mut out = 0u16;
    const MASKS: [u32; 16] = [
        btn::CROSS, btn::CIRCLE, btn::SQUARE, btn::TRIANGLE,
        btn::L1, btn::R1, btn::L3, btn::R3,
        btn::SHARE, btn::OPTIONS, btn::PS, btn::TOUCHPAD,
        btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT,
    ];
    for i in 0..16 {
        if (pressed & MASKS[i]) != 0 {
            out |= cached_bits[i];
        }
    }
    out
}

fn map_buttons(s: &RawState, c: &Config) -> u16 {
    let pressed = s.buttons | btn::hat(s.hat);
    let mut out = 0u16;
    for key in Config::DS4_KEYS {
        let bit = btn_from_name(key);
        if bit != 0 && (pressed & bit) != 0 {
            out |= Config::xbox_bit(c.resolved_target(key));
        }
    }
    out
}

fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("PadBridge");
    // Settings used to live in %APPDATA%\PS4toXbox. Move them over once so
    // existing settings and profiles are kept.
    let old = base.join("PS4toXbox");
    if !dir.exists() && old.is_dir() {
        let _ = std::fs::rename(&old, &dir);
    }
    dir
}
fn config_path() -> PathBuf { app_data_dir().join("config.json") }
pub fn profiles_dir() -> PathBuf { app_data_dir().join("profiles") }

fn sanitize_profile_name(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|ch| !matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.chars().take(48).collect())
}

fn profile_path(name: &str) -> Result<PathBuf, String> {
    let safe = sanitize_profile_name(name).ok_or_else(|| "Enter a valid profile name.".to_string())?;
    Ok(profiles_dir().join(format!("{safe}.json")))
}

fn write_json_atomic(path: &PathBuf, cfg: &Config) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let data = serde_json::to_vec_pretty(cfg).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
    if let Err(err) = std::fs::rename(&tmp, path) {
        // On Windows, rename can fail if destination exists; fall back to replace.
        if path.exists() {
            let _ = std::fs::remove_file(path);
        }
        std::fs::rename(&tmp, path).map_err(|_| {
            let _ = std::fs::remove_file(&tmp);
            err.to_string()
        })?;
    }
    Ok(())
}

pub fn load_config() -> Config {
    let path = config_path();
    let Ok(bytes) = std::fs::read(&path) else {
        return Config::default();
    };
    match serde_json::from_slice::<Config>(&bytes) {
        Ok(cfg) => {
            let mut cfg = cfg.sanitized();
            // One-time switch for this build: settings saved by earlier versions
            // have hiding off (their default). Turn it on once and remember that,
            // so a later choice to turn it off is kept.
            if !cfg.hidhide_default_applied {
                cfg.hide_controller = true;
                cfg.hidhide_default_applied = true;
                save_config(&cfg);
            }
            cfg
        }
        Err(_) => {
            // Preserve the unreadable config instead of silently overwriting it on next save.
            let backup = path.with_extension("json.bak");
            let _ = std::fs::copy(&path, &backup);
            Config::default()
        }
    }
}

enum WriteJob {
    Save(Config),
    Flush(mpsc::Sender<()>),
}

/// One background thread writes config.json, so clicks never wait on the disk.
/// Writes stay in order, and a burst of changes collapses into the newest one.
fn config_writer() -> &'static mpsc::Sender<WriteJob> {
    static WRITER: std::sync::OnceLock<mpsc::Sender<WriteJob>> = std::sync::OnceLock::new();
    WRITER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<WriteJob>();
        thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut latest = None;
                let mut waiters = Vec::new();
                for job in std::iter::once(first).chain(rx.try_iter()) {
                    match job {
                        WriteJob::Save(c) => latest = Some(c),
                        WriteJob::Flush(done) => waiters.push(done),
                    }
                }
                // Temp file then rename, so a crash can't leave a truncated file.
                if let Some(c) = latest {
                    let _ = write_json_atomic(&config_path(), &c);
                }
                for done in waiters {
                    let _ = done.send(());
                }
            }
        });
        tx
    })
}

pub fn save_config(c: &Config) {
    let _ = config_writer().send(WriteJob::Save(c.clone().sanitized()));
}

static WINDOW_SIZE: std::sync::Mutex<Option<(f32, f32)>> = std::sync::Mutex::new(None);

pub fn note_window_size(w: f32, h: f32) {
    if let Ok(mut s) = WINDOW_SIZE.lock() { *s = Some((w, h)); }
}

pub fn saved_window_size() -> Option<(f32, f32)> {
    let text = std::fs::read_to_string(config_path().with_file_name("window.txt")).ok()?;
    let (w, h) = text.trim().split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// Waits (briefly) for pending writes; call before the app exits.
pub fn flush_config_writes() {
    hidhide::restore();
    if let Some((w, h)) = WINDOW_SIZE.lock().ok().and_then(|s| *s) {
        let _ = std::fs::write(config_path().with_file_name("window.txt"), format!("{w}x{h}"));
    }
    let (tx, rx) = mpsc::channel();
    if config_writer().send(WriteJob::Flush(tx)).is_ok() {
        let _ = rx.recv_timeout(Duration::from_secs(2));
    }
}

pub fn list_profiles() -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(profiles_dir()) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("json") {
                p.file_stem().and_then(|s| s.to_str()).map(String::from)
            } else {
                None
            }
        })
        .collect();
    names.sort_by_key(|a| a.to_lowercase());
    names
}

pub fn save_profile(name: &str, cfg: &Config) -> Result<String, String> {
    let safe = sanitize_profile_name(name).ok_or_else(|| "Enter a valid profile name.".to_string())?;
    let mut to_save = cfg.clone().sanitized();
    to_save.active_profile = safe.clone();
    write_json_atomic(&profiles_dir().join(format!("{safe}.json")), &to_save)?;
    Ok(safe)
}

pub fn load_profile(name: &str) -> Result<Config, String> {
    let path = profile_path(name)?;
    let bytes = std::fs::read(&path).map_err(|e| format!("Could not read profile: {e}"))?;
    serde_json::from_slice::<Config>(&bytes)
        .map(Config::sanitized)
        .map_err(|e| format!("Invalid profile file: {e}"))
}

pub fn delete_profile(name: &str) -> Result<(), String> {
    let path = profile_path(name)?;
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub fn set_startup(enabled:bool)->Result<(),String>{
    use winreg::{enums::{HKEY_CURRENT_USER,KEY_SET_VALUE},RegKey};
    let key=RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags("Software\\Microsoft\\Windows\\CurrentVersion\\Run",KEY_SET_VALUE).map_err(|e|e.to_string())?;
    if enabled {let exe=std::env::current_exe().map_err(|e|e.to_string())?;key.set_value("PadBridge",&format!("\"{}\" --minimized",exe.display())).map_err(|e|e.to_string())?;let _=key.delete_value("PS4toXbox");} else {let _=key.delete_value("PadBridge");let _=key.delete_value("PS4toXbox");}
    Ok(())
}


// ───────────────────────────── design tokens ─────────────────────────────
pub fn btn_from_name(name:&str)->u32{
    match name{
        "square"=>btn::SQUARE,"cross"=>btn::CROSS,"circle"=>btn::CIRCLE,"triangle"=>btn::TRIANGLE,
        "l1"=>btn::L1,"r1"=>btn::R1,"share"=>btn::SHARE,"options"=>btn::OPTIONS,
        "l3"=>btn::L3,"r3"=>btn::R3,"ps"=>btn::PS,"touchpad"=>btn::TOUCHPAD,
        "up"=>btn::UP,"down"=>btn::DOWN,"left"=>btn::LEFT,"right"=>btn::RIGHT,_=>0,
    }
}
