//! Small OS helpers that differ between Windows and Linux.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

pub static SHOW_REQUESTED: AtomicBool = AtomicBool::new(false);
pub static HIDE_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn request_show() {
    SHOW_REQUESTED.store(true, Ordering::Release);
}

pub fn take_show_request() -> bool {
    SHOW_REQUESTED.swap(false, Ordering::AcqRel)
}

pub fn request_hide() {
    HIDE_REQUESTED.store(true, Ordering::Release);
}

pub fn take_hide_request() -> bool {
    HIDE_REQUESTED.swap(false, Ordering::AcqRel)
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::Path;
    use std::sync::Mutex;
    use std::thread;

    static LOCK_FILE: Mutex<Option<File>> = Mutex::new(None);

    fn runtime_dir() -> PathBuf {
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
    }

    fn lock_path() -> PathBuf {
        runtime_dir().join("ps4-to-xbox.lock")
    }
    fn sock_path() -> PathBuf {
        runtime_dir().join("ps4-to-xbox.sock")
    }

    pub fn ensure_single_instance() -> bool {
        let path = lock_path();
        let file = match OpenOptions::new()
            .create(true)
            .write(true)
            .read(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(f) => f,
            Err(_) => return true,
        };
        let rc = unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&file), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            // Another instance is running: ask it to show its window.
            if let Ok(mut stream) = UnixStream::connect(sock_path()) {
                let _ = stream.write_all(b"show");
            }
            return false;
        }
        if let Ok(mut slot) = LOCK_FILE.lock() {
            *slot = Some(file);
        }
        let sock = sock_path();
        let _ = std::fs::remove_file(&sock);
        if let Ok(listener) = UnixListener::bind(&sock) {
            let _ = listener.set_nonblocking(true);
            thread::spawn(move || {
                for stream in listener.incoming() {
                    match stream {
                        Ok(mut s) => {
                            let mut buf = [0u8; 8];
                            let _ = s.read(&mut buf);
                            super::request_show();
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(std::time::Duration::from_millis(200));
                        }
                        Err(_) => break,
                    }
                }
            });
        }
        true
    }

    pub fn autostart_path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("autostart").join("ps4-to-xbox.desktop")
    }

    pub fn set_startup(enabled: bool) -> Result<(), String> {
        let path = autostart_path();
        if enabled {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let desktop = format!(
                "[Desktop Entry]\nType=Application\nName=PadBridge\nComment=Use a DualShock 4 as an Xbox 360 controller\nExec=\"{}\" --minimized\nX-GNOME-Autostart-enabled=true\nTerminal=false\n",
                exe.display()
            );
            std::fs::write(&path, desktop).map_err(|e| e.to_string())?;
        } else if path.exists() {
            std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn open_folder(dir: &Path) {
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }

    // X11 hide/show. Wayland uses the GPUI minimize/activate path via flags.
    static X_DISPLAY: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

    #[link(name = "X11")]
    extern "C" {
        fn XOpenDisplay(name: *const libc::c_char) -> *mut libc::c_void;
        fn XUnmapWindow(display: *mut libc::c_void, window: libc::c_ulong) -> libc::c_int;
        fn XMapRaised(display: *mut libc::c_void, window: libc::c_ulong) -> libc::c_int;
        fn XFlush(display: *mut libc::c_void) -> libc::c_int;
        fn XRaiseWindow(display: *mut libc::c_void, window: libc::c_ulong) -> libc::c_int;
    }

    fn display() -> *mut libc::c_void {
        let current = X_DISPLAY.load(std::sync::atomic::Ordering::Acquire);
        if current != 0 {
            return current as *mut libc::c_void;
        }
        let ptr = unsafe { XOpenDisplay(std::ptr::null()) };
        if !ptr.is_null() {
            X_DISPLAY.store(ptr as isize, std::sync::atomic::Ordering::Release);
        }
        ptr
    }

    pub fn hide_x11_window(window: isize) {
        if window == 0 {
            super::request_hide();
            return;
        }
        let dpy = display();
        if dpy.is_null() {
            super::request_hide();
            return;
        }
        unsafe {
            XUnmapWindow(dpy, window as libc::c_ulong);
            XFlush(dpy);
        }
    }

    pub fn show_x11_window(window: isize) {
        if window == 0 {
            super::request_show();
            return;
        }
        let dpy = display();
        if dpy.is_null() {
            super::request_show();
            return;
        }
        unsafe {
            XMapRaised(dpy, window as libc::c_ulong);
            XRaiseWindow(dpy, window as libc::c_ulong);
            XFlush(dpy);
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux::{ensure_single_instance, hide_x11_window, open_folder, set_startup, show_x11_window};

#[cfg(not(target_os = "linux"))]
pub fn open_folder(_dir: &std::path::Path) {}
