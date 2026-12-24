//! StatusNotifierItem tray for Linux. ksni talks D-Bus directly, so PadBridge
//! does not need a GTK event loop next to GPUI.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug)]
pub enum TrayCmd {
    Show,
    Quit,
}

struct PadBridgeTray {
    tx: Sender<TrayCmd>,
}

impl ksni::Tray for PadBridgeTray {
    fn id(&self) -> String {
        "ps4-to-xbox".into()
    }
    fn title(&self) -> String {
        "PadBridge".into()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "PadBridge — running in background".into(),
            ..Default::default()
        }
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let rgba = include_bytes!("tray.rgba");
        let mut data = Vec::with_capacity(rgba.len());
        for px in rgba.chunks_exact(4) {
            // ksni wants ARGB32 in network byte order.
            data.extend_from_slice(&[px[3], px[0], px[1], px[2]]);
        }
        vec![ksni::Icon {
            width: 32,
            height: 32,
            data,
        }]
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayCmd::Show);
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: "Open PadBridge".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCmd::Show);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCmd::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

static RX: OnceLock<Mutex<Receiver<TrayCmd>>> = OnceLock::new();
static ALIVE: AtomicBool = AtomicBool::new(false);

pub struct TrayHandle {
    handle: ksni::blocking::Handle<PadBridgeTray>,
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        self.handle.shutdown();
        ALIVE.store(false, Ordering::Release);
    }
}

pub fn build() -> Option<TrayHandle> {
    use ksni::blocking::TrayMethods;
    let (tx, rx) = mpsc::channel();
    let tray = PadBridgeTray { tx };
    let handle = tray.spawn().ok()?;
    let _ = RX.set(Mutex::new(rx));
    ALIVE.store(true, Ordering::Release);
    Some(TrayHandle { handle })
}

pub fn poll() -> Vec<TrayCmd> {
    let mut out = Vec::new();
    if let Some(rx) = RX.get() {
        if let Ok(rx) = rx.lock() {
            while let Ok(cmd) = rx.try_recv() {
                out.push(cmd);
            }
        }
    }
    out
}

pub fn alive() -> bool {
    ALIVE.load(Ordering::Acquire)
}
