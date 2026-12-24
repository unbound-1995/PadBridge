//! Hide the physical DualShock 4 from other programs on Linux.
//!
//! Games usually read the pad through evdev (`/dev/input/event*`) or hidraw.
//! PadBridge already holds a hidraw handle for its own reads. While the bridge
//! is running this module:
//! 1. exclusively grabs every evdev node that belongs to the DualShock 4, so
//!    other evdev clients stop receiving its events;
//! 2. if the process is allowed to, drops the permission bits on the pad's
//!    hidraw, event, and js nodes so new opens fail.
//!
//! Permission changes are recorded on disk first so a crash can be undone on
//! the next launch. Grabs are released automatically when the process exits.

use std::ffi::CStr;
use std::fs::{self, File, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const SONY_VID: u16 = 0x054C;
const DS4_PIDS: [u16; 3] = [0x05C4, 0x09CC, 0x0BA0];

static LOCK: Mutex<HideState> = Mutex::new(HideState {
    grabs: Vec::new(),
    active: false,
});

struct HideState {
    grabs: Vec<File>,
    active: bool,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct ModeRecord {
    nodes: Vec<NodeMode>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct NodeMode {
    path: String,
    mode: u32,
}

fn record_path() -> PathBuf {
    crate::app_data_dir().join("linux-hide.json")
}

fn load_record() -> ModeRecord {
    fs::read(record_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_record(record: &ModeRecord) -> bool {
    let path = record_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    serde_json::to_vec(record)
        .ok()
        .and_then(|bytes| fs::write(path, bytes).ok())
        .is_some()
}

fn hidraw_name(path: &CStr) -> Option<String> {
    let raw = path.to_string_lossy();
    let name = Path::new(raw.as_ref())
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(raw.as_ref());
    if name.starts_with("hidraw") {
        Some(name.to_string())
    } else {
        None
    }
}

fn hid_device_sysfs(hidraw: &str) -> Option<PathBuf> {
    let link = PathBuf::from(format!("/sys/class/hidraw/{hidraw}/device"));
    fs::canonicalize(link).ok()
}

fn read_hex_id(path: &Path) -> Option<u16> {
    let text = fs::read_to_string(path).ok()?;
    u16::from_str_radix(text.trim(), 16).ok()
}

fn is_ds4_hid(device: &Path) -> bool {
    let vid = read_hex_id(&device.join("id/vendor"));
    let pid = read_hex_id(&device.join("id/product"));
    matches!((vid, pid), (Some(SONY_VID), Some(pid)) if DS4_PIDS.contains(&pid))
}

fn collect_nodes(hidraw: &str) -> Vec<PathBuf> {
    let mut nodes = Vec::new();
    let dev_hidraw = PathBuf::from(format!("/dev/{hidraw}"));
    if dev_hidraw.exists() {
        nodes.push(dev_hidraw);
    }
    let Some(hid) = hid_device_sysfs(hidraw) else {
        return nodes;
    };
    let hid_key = hid.to_string_lossy().into_owned();
    let Ok(entries) = fs::read_dir("/sys/class/input") else {
        return nodes;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !(name.starts_with("event") || name.starts_with("js")) {
            continue;
        }
        let device_link = entry.path().join("device");
        let Ok(target) = fs::canonicalize(&device_link) else {
            continue;
        };
        if target.to_string_lossy().contains(&hid_key) || hid_key.contains(&*target.to_string_lossy())
        {
            nodes.push(PathBuf::from(format!("/dev/input/{name}")));
        }
    }
    nodes.sort();
    nodes.dedup();
    nodes
}

fn eviocgrab() -> libc::c_ulong {
    // EVIOCGRAB = _IOW('E', 0x90, int)
    ((1u32 << 30) | (4u32 << 16) | ((b'E' as u32) << 8) | 0x90) as libc::c_ulong
}

fn grab_event(path: &Path) -> Option<File> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    let rc = unsafe { libc::ioctl(file.as_raw_fd(), eviocgrab(), 1) };
    if rc == 0 {
        Some(file)
    } else {
        None
    }
}

fn chmod_node(path: &Path, mode: u32) -> bool {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).is_ok()
}

fn current_mode(path: &Path) -> Option<u32> {
    fs::metadata(path).ok().map(|m| m.permissions().mode() & 0o777)
}

/// Hide the DualShock 4 identified by an hidapi path (`/dev/hidrawN`).
/// Returns true when at least the evdev grab or a permission hide succeeded.
pub fn engage_path(path: &CStr) -> bool {
    let Some(hidraw) = hidraw_name(path) else {
        return engage_any();
    };
    if let Some(hid) = hid_device_sysfs(&hidraw) {
        if !is_ds4_hid(&hid) {
            return false;
        }
    }
    engage_nodes(&collect_nodes(&hidraw), Some(&format!("/dev/{hidraw}")))
}

/// Hide every present DualShock 4. Used when the hidapi path is not a hidraw node.
pub fn engage_any() -> bool {
    let Ok(entries) = fs::read_dir("/sys/class/hidraw") else {
        return false;
    };
    let mut any = false;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(hid) = hid_device_sysfs(&name) else {
            continue;
        };
        if is_ds4_hid(&hid) {
            any |= engage_nodes(&collect_nodes(&name), Some(&format!("/dev/{name}")));
        }
    }
    any
}

fn engage_nodes(nodes: &[PathBuf], _hidraw: Option<&str>) -> bool {
    let Ok(mut state) = LOCK.lock() else {
        return false;
    };
    // Drop previous grabs before taking new ones.
    state.grabs.clear();

    let mut record = load_record();
    let mut grabbed = false;
    let mut chmodded = false;

    for node in nodes {
        let path = node.to_string_lossy();
        if path.contains("/event") {
            if let Some(file) = grab_event(node) {
                state.grabs.push(file);
                grabbed = true;
            }
        }
        if let Some(mode) = current_mode(node) {
            if mode != 0 {
                if !record.nodes.iter().any(|n| n.path == path) {
                    record.nodes.push(NodeMode {
                        path: path.into_owned(),
                        mode,
                    });
                }
            }
        }
    }
    // Persist original modes before changing them.
    if !record.nodes.is_empty() && !save_record(&record) {
        // Still try to grab; permission hide is optional.
    } else {
        for node in &record.nodes {
            if chmod_node(Path::new(&node.path), 0) {
                chmodded = true;
            }
        }
    }

    state.active = grabbed || chmodded;
    state.active
}

pub fn restore() {
    if let Ok(mut state) = LOCK.lock() {
        state.grabs.clear();
        state.active = false;
    }
    let record = load_record();
    let mut remaining = Vec::new();
    for node in record.nodes {
        if Path::new(&node.path).exists() && !chmod_node(Path::new(&node.path), node.mode) {
            remaining.push(node);
        }
    }
    if remaining.is_empty() {
        let _ = fs::remove_file(record_path());
    } else {
        let _ = save_record(&ModeRecord { nodes: remaining });
    }
}

pub fn restore_if_idle() {
    let idle = LOCK.lock().map(|s| !s.active).unwrap_or(true);
    if idle {
        restore();
    }
}

pub fn active() -> bool {
    LOCK.lock().map(|s| s.active).unwrap_or(false)
}
