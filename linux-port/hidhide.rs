//! Hide the physical DualShock 4 while the virtual Xbox controller is active.
//! Windows drives HidHide when it is installed. Linux uses evdev grabs and,
//! when permissions allow, hides the pad's device nodes.

#[cfg(windows)]
mod imp {
    //! Drives HidHide's command line tool so games only see the virtual controller.
    //! Only settings this app added are undone, and they are recorded on disk first
    //! so a crash can be cleaned up on the next launch.

    use std::{path::PathBuf, process::Command, sync::atomic::{AtomicBool, Ordering}, sync::Mutex};

    const SONY_PADS: [&str; 3] = ["05C4", "09CC", "0BA0"];
    static LOCK: Mutex<()> = Mutex::new(());
    pub static HIDING: AtomicBool = AtomicBool::new(false);

    #[derive(Default, serde::Serialize, serde::Deserialize)]
    struct Changes {
        app: Option<String>,
        devices: Vec<String>,
        cloak: bool,
    }

    fn cli() -> Option<PathBuf> {
        static PATH: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
        PATH.get_or_init(|| {
            let root = std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles"))?;
            let p = PathBuf::from(root).join(r"Nefarius Software Solutions\HidHide\x64\HidHideCLI.exe");
            p.exists().then_some(p)
        })
        .clone()
    }

    pub fn installed() -> bool { cli().is_some() }

    fn run(args: &[String]) -> Option<String> {
        let mut cmd = Command::new(cli()?);
        cmd.args(args);
        std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
        let out = cmd.output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn record_path() -> PathBuf {
        let dir = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        dir.join("ps4-to-xbox-hidhide.json")
    }

    fn load() -> Changes {
        std::fs::read(record_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Present DualShock 4 device paths, taken from HidHide's JSON inventory.
    fn sony_paths(json: &str) -> Vec<String> {
        fn walk(v: &serde_json::Value, out: &mut Vec<String>) {
            match v {
                serde_json::Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
                serde_json::Value::Object(o) => {
                    if o.get("present").and_then(|p| p.as_bool()) != Some(false) {
                        for key in ["deviceInstancePath", "baseContainerDeviceInstancePath"] {
                            if let Some(p) = o.get(key).and_then(|p| p.as_str()) {
                                let u = p.to_ascii_uppercase();
                                if u.contains("054C") && SONY_PADS.iter().any(|id| u.contains(id)) {
                                    out.push(p.to_string());
                                }
                            }
                        }
                    }
                    o.values().for_each(|v| walk(v, out));
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        if let Ok(v) = serde_json::from_str(json) { walk(&v, &mut out); }
        out.sort();
        out.dedup();
        out
    }

    /// Startup cleanup for a crash. Skipped once a controller has already been hidden.
    pub fn restore_if_idle() {
        let _guard = LOCK.lock();
        if !HIDING.load(Ordering::Acquire) { undo(); }
    }

    /// Call each time a controller connects.
    pub fn engage() {
        let _guard = LOCK.lock();
        let Ok(exe) = std::env::current_exe() else { return };
        let exe = exe.display().to_string();
        let (Some(gaming), Some(apps), Some(hidden), Some(cloak)) = (
            run(&["--dev-gaming".into()]),
            run(&["--app-list".into()]),
            run(&["--dev-list".into()]),
            run(&["--cloak-state".into()]),
        ) else { return };
        let pads = sony_paths(&gaming);
        if pads.is_empty() { return; }
        let (apps, hidden) = (apps.to_lowercase(), hidden.to_lowercase());
        let mut changes = load();
        let mut args = Vec::new();
        if !apps.contains(&exe.to_lowercase()) {
            args.extend(["--app-reg".to_string(), exe.clone()]);
            changes.app = Some(exe);
        }
        for pad in &pads {
            if !hidden.contains(&format!("\"{}\"", pad.to_lowercase())) {
                args.extend(["--dev-hide".to_string(), pad.clone()]);
                changes.devices.push(pad.clone());
            }
        }
        if cloak.contains("--cloak-off") {
            args.push("--cloak-on".into());
            changes.cloak = true;
        }
        let Ok(bytes) = serde_json::to_vec(&changes) else { return };
        if std::fs::write(record_path(), bytes).is_err() { return; }
        let ok = args.is_empty() || run(&args).is_some();
        HIDING.store(ok, Ordering::Release);
    }

    /// Undoes whatever `engage` changed. Safe to call when there is nothing to undo.
    pub fn restore() {
        let _guard = LOCK.lock();
        undo();
    }

    fn undo() {
        HIDING.store(false, Ordering::Release);
        if !record_path().exists() { return; }
        let changes = load();
        let mut args = Vec::new();
        for pad in changes.devices { args.extend(["--dev-unhide".to_string(), pad]); }
        if changes.cloak { args.push("--cloak-off".into()); }
        if let Some(app) = changes.app { args.extend(["--app-unreg".to_string(), app]); }
        // Keep the record if HidHide refused, so the next launch tries again.
        if args.is_empty() || run(&args).is_some() {
            let _ = std::fs::remove_file(record_path());
        }
    }

    pub fn engage_path(_path: &std::ffi::CStr) {
        engage();
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::ffi::CStr;
    use std::sync::atomic::{AtomicBool, Ordering};

    pub static HIDING: AtomicBool = AtomicBool::new(false);

    /// Linux hiding is built in; there is no HidHide install to detect.
    pub fn installed() -> bool {
        true
    }

    pub fn restore_if_idle() {
        crate::hide_linux::restore_if_idle();
        HIDING.store(crate::hide_linux::active(), Ordering::Release);
    }

    pub fn engage() {
        let ok = crate::hide_linux::engage_any();
        HIDING.store(ok, Ordering::Release);
    }

    pub fn engage_path(path: &CStr) {
        let ok = crate::hide_linux::engage_path(path);
        HIDING.store(ok, Ordering::Release);
    }

    pub fn restore() {
        crate::hide_linux::restore();
        HIDING.store(false, Ordering::Release);
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    use std::sync::atomic::AtomicBool;
    pub static HIDING: AtomicBool = AtomicBool::new(false);
    pub fn installed() -> bool { false }
    pub fn restore_if_idle() {}
    pub fn engage() {}
    pub fn engage_path(_path: &std::ffi::CStr) {}
    pub fn restore() {}
}

pub use imp::*;
