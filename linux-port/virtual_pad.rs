//! Virtual Xbox 360 controller.
//! Windows uses ViGEmBus. Linux uses the kernel uinput interface and presents
//! the same identifiers and axes as the xpad driver so games see an Xbox pad.

#[derive(Clone, Copy, Default)]
pub struct XButtons(pub u16);

#[derive(Clone, Copy, Default)]
pub struct XGamepad {
    pub buttons: XButtons,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

pub fn driver_label() -> &'static str {
    #[cfg(windows)]
    {
        "ViGEmBus"
    }
    #[cfg(target_os = "linux")]
    {
        "uinput"
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        "virtual pad"
    }
}

pub fn unavailable_prefix() -> &'static str {
    #[cfg(windows)]
    {
        "ViGEmBus driver unavailable"
    }
    #[cfg(not(windows))]
    {
        "uinput unavailable"
    }
}

#[cfg(windows)]
mod platform {
    use super::{XGamepad, driver_label};
    use vigem_client::{Client, TargetId, XButtons as VigemButtons, XGamepad as VigemPad, Xbox360Wired};

    pub struct VirtualPad {
        target: Xbox360Wired<Client>,
    }

    impl VirtualPad {
        pub fn connect() -> Result<Self, String> {
            let client = Client::connect().map_err(|e| {
                format!("ViGEmBus driver unavailable ({e}). Install it, then press Start.")
            })?;
            let mut target = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
            target
                .plugin()
                .and_then(|_| target.wait_ready())
                .map_err(|e| format!("Could not create the virtual controller ({e})."))?;
            Ok(Self { target })
        }

        pub fn update(&mut self, pad: &XGamepad) -> Result<(), ()> {
            let mapped = VigemPad {
                buttons: VigemButtons(pad.buttons.0),
                left_trigger: pad.left_trigger,
                right_trigger: pad.right_trigger,
                thumb_lx: pad.thumb_lx,
                thumb_ly: pad.thumb_ly,
                thumb_rx: pad.thumb_rx,
                thumb_ry: pad.thumb_ry,
            };
            self.target.update(&mapped).map_err(|_| ())
        }

        pub fn unplug(&mut self) {
            let _ = self.target.update(&VigemPad::default());
            let _ = self.target.unplug();
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::XGamepad;
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;

    const UINPUT_MAX_NAME_SIZE: usize = 80;
    const ABS_CNT: usize = 0x40;

    const EV_SYN: u16 = 0x00;
    const EV_KEY: u16 = 0x01;
    const EV_ABS: u16 = 0x03;
    const SYN_REPORT: i32 = 0;

    const ABS_X: u16 = 0x00;
    const ABS_Y: u16 = 0x01;
    const ABS_Z: u16 = 0x02;
    const ABS_RX: u16 = 0x03;
    const ABS_RY: u16 = 0x04;
    const ABS_RZ: u16 = 0x05;
    const ABS_HAT0X: u16 = 0x10;
    const ABS_HAT0Y: u16 = 0x11;

    const BTN_SOUTH: u16 = 0x130;
    const BTN_EAST: u16 = 0x131;
    const BTN_NORTH: u16 = 0x133;
    const BTN_WEST: u16 = 0x134;
    const BTN_TL: u16 = 0x136;
    const BTN_TR: u16 = 0x137;
    const BTN_SELECT: u16 = 0x13a;
    const BTN_START: u16 = 0x13b;
    const BTN_MODE: u16 = 0x13c;
    const BTN_THUMBL: u16 = 0x13d;
    const BTN_THUMBR: u16 = 0x13e;

    const BUS_USB: u16 = 0x03;
    const XBOX_VID: u16 = 0x045e;
    const XBOX_PID: u16 = 0x028e;
    const XBOX_VERSION: u16 = 0x0110;

    // XInput / ViGEm button bits used by the rest of PadBridge.
    const X_DPAD_UP: u16 = 0x0001;
    const X_DPAD_DOWN: u16 = 0x0002;
    const X_DPAD_LEFT: u16 = 0x0004;
    const X_DPAD_RIGHT: u16 = 0x0008;
    const X_START: u16 = 0x0010;
    const X_BACK: u16 = 0x0020;
    const X_LEFT_THUMB: u16 = 0x0040;
    const X_RIGHT_THUMB: u16 = 0x0080;
    const X_LEFT_SHOULDER: u16 = 0x0100;
    const X_RIGHT_SHOULDER: u16 = 0x0200;
    const X_GUIDE: u16 = 0x0400;
    const X_A: u16 = 0x1000;
    const X_B: u16 = 0x2000;
    const X_X: u16 = 0x4000;
    const X_Y: u16 = 0x8000;

    fn iow(nr: u8, size: usize) -> libc::c_ulong {
        // _IOW('U', nr, size)
        ((1u32 << 30) | ((size as u32) << 16) | ((b'U' as u32) << 8) | nr as u32) as libc::c_ulong
    }
    fn io(nr: u8) -> libc::c_ulong {
        (((b'U' as u32) << 8) | nr as u32) as libc::c_ulong
    }

    #[repr(C)]
    struct InputId {
        bustype: u16,
        vendor: u16,
        product: u16,
        version: u16,
    }

    #[repr(C)]
    struct UinputSetup {
        id: InputId,
        name: [libc::c_char; UINPUT_MAX_NAME_SIZE],
        ff_effects_max: u32,
    }

    #[repr(C)]
    struct InputAbsinfo {
        value: i32,
        minimum: i32,
        maximum: i32,
        fuzz: i32,
        flat: i32,
        resolution: i32,
    }

    #[repr(C)]
    struct UinputAbsSetup {
        code: u16,
        absinfo: InputAbsinfo,
    }

    #[repr(C)]
    struct InputEvent {
        time: libc::timeval,
        type_: u16,
        code: u16,
        value: i32,
    }

    pub struct VirtualPad {
        file: File,
        last: XGamepad,
    }

    impl VirtualPad {
        pub fn connect() -> Result<Self, String> {
            let file = OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NONBLOCK)
                .open("/dev/uinput")
                .map_err(|e| {
                    format!(
                        "uinput unavailable ({e}). Load the uinput module and grant access to /dev/uinput, then press Start."
                    )
                })?;
            let fd = file.as_raw_fd();
            setup_device(fd).map_err(|e| format!("Could not create the virtual controller ({e})."))?;
            Ok(Self {
                file,
                last: XGamepad::default(),
            })
        }

        pub fn update(&mut self, pad: &XGamepad) -> Result<(), ()> {
            emit_state(self.file.as_raw_fd(), pad, &self.last).map_err(|_| ())?;
            self.last = *pad;
            Ok(())
        }

        pub fn unplug(&mut self) {
            let _ = self.update(&XGamepad::default());
            unsafe {
                libc::ioctl(self.file.as_raw_fd(), io(2)); // UI_DEV_DESTROY
            }
        }
    }

    impl Drop for VirtualPad {
        fn drop(&mut self) {
            self.unplug();
        }
    }

    fn ioctl_set(fd: i32, req: libc::c_ulong, value: i32) -> io::Result<()> {
        let rc = unsafe { libc::ioctl(fd, req, value) };
        if rc < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    fn setup_device(fd: i32) -> io::Result<()> {
        ioctl_set(fd, iow(100, 4), EV_KEY as i32)?;
        ioctl_set(fd, iow(100, 4), EV_ABS as i32)?;
        ioctl_set(fd, iow(100, 4), EV_SYN as i32)?;
        for key in [
            BTN_SOUTH, BTN_EAST, BTN_NORTH, BTN_WEST, BTN_TL, BTN_TR, BTN_SELECT, BTN_START,
            BTN_MODE, BTN_THUMBL, BTN_THUMBR,
        ] {
            ioctl_set(fd, iow(101, 4), key as i32)?;
        }
        for abs in [ABS_X, ABS_Y, ABS_RX, ABS_RY, ABS_Z, ABS_RZ, ABS_HAT0X, ABS_HAT0Y] {
            ioctl_set(fd, iow(103, 4), abs as i32)?;
        }

        let mut setup = UinputSetup {
            id: InputId {
                bustype: BUS_USB,
                vendor: XBOX_VID,
                product: XBOX_PID,
                version: XBOX_VERSION,
            },
            name: [0; UINPUT_MAX_NAME_SIZE],
            ff_effects_max: 0,
        };
        let name = b"Microsoft X-Box 360 pad";
        for (dst, src) in setup.name.iter_mut().zip(name.iter()) {
            *dst = *src as libc::c_char;
        }
        let rc = unsafe { libc::ioctl(fd, iow(3, std::mem::size_of::<UinputSetup>()), &setup) };
        if rc < 0 {
            // Older kernels: UI_DEV_SETUP is missing, fall back to uinput_user_dev.
            write_user_dev(fd)?;
        } else {
            for (code, min, max, flat) in [
                (ABS_X, -32768, 32767, 16),
                (ABS_Y, -32768, 32767, 16),
                (ABS_RX, -32768, 32767, 16),
                (ABS_RY, -32768, 32767, 16),
                (ABS_Z, 0, 255, 0),
                (ABS_RZ, 0, 255, 0),
                (ABS_HAT0X, -1, 1, 0),
                (ABS_HAT0Y, -1, 1, 0),
            ] {
                let abs = UinputAbsSetup {
                    code,
                    absinfo: InputAbsinfo {
                        value: 0,
                        minimum: min,
                        maximum: max,
                        fuzz: 0,
                        flat,
                        resolution: 0,
                    },
                };
                let rc = unsafe { libc::ioctl(fd, iow(4, std::mem::size_of::<UinputAbsSetup>()), &abs) };
                if rc < 0 {
                    return Err(io::Error::last_os_error());
                }
            }
        }

        let rc = unsafe { libc::ioctl(fd, io(1)) }; // UI_DEV_CREATE
        if rc < 0 {
            return Err(io::Error::last_os_error());
        }
        // Give udev a moment to create the event node before the first report.
        std::thread::sleep(std::time::Duration::from_millis(50));
        let _ = ABS_CNT;
        Ok(())
    }

    fn write_user_dev(fd: i32) -> io::Result<()> {
        #[repr(C)]
        struct UinputUserDev {
            name: [libc::c_char; UINPUT_MAX_NAME_SIZE],
            id: InputId,
            ff_effects_max: u32,
            absmax: [i32; ABS_CNT],
            absmin: [i32; ABS_CNT],
            absfuzz: [i32; ABS_CNT],
            absflat: [i32; ABS_CNT],
        }
        let mut dev = UinputUserDev {
            name: [0; UINPUT_MAX_NAME_SIZE],
            id: InputId {
                bustype: BUS_USB,
                vendor: XBOX_VID,
                product: XBOX_PID,
                version: XBOX_VERSION,
            },
            ff_effects_max: 0,
            absmax: [0; ABS_CNT],
            absmin: [0; ABS_CNT],
            absfuzz: [0; ABS_CNT],
            absflat: [0; ABS_CNT],
        };
        let name = b"Microsoft X-Box 360 pad";
        for (dst, src) in dev.name.iter_mut().zip(name.iter()) {
            *dst = *src as libc::c_char;
        }
        for (axis, min, max, flat) in [
            (ABS_X, -32768, 32767, 16),
            (ABS_Y, -32768, 32767, 16),
            (ABS_RX, -32768, 32767, 16),
            (ABS_RY, -32768, 32767, 16),
            (ABS_Z, 0, 255, 0),
            (ABS_RZ, 0, 255, 0),
            (ABS_HAT0X, -1, 1, 0),
            (ABS_HAT0Y, -1, 1, 0),
        ] {
            dev.absmin[axis as usize] = min;
            dev.absmax[axis as usize] = max;
            dev.absflat[axis as usize] = flat;
        }
        let bytes = unsafe {
            std::slice::from_raw_parts(
                (&dev as *const UinputUserDev) as *const u8,
                std::mem::size_of::<UinputUserDev>(),
            )
        };
        let mut written = 0;
        while written < bytes.len() {
            let n = unsafe { libc::write(fd, bytes[written..].as_ptr() as *const _, bytes.len() - written) };
            if n < 0 {
                return Err(io::Error::last_os_error());
            }
            written += n as usize;
        }
        Ok(())
    }

    fn emit(fd: i32, type_: u16, code: u16, value: i32) -> io::Result<()> {
        let ev = InputEvent {
            time: libc::timeval {
                tv_sec: 0,
                tv_usec: 0,
            },
            type_,
            code,
            value,
        };
        let bytes = unsafe {
            std::slice::from_raw_parts(
                (&ev as *const InputEvent) as *const u8,
                std::mem::size_of::<InputEvent>(),
            )
        };
        let mut written = 0;
        while written < bytes.len() {
            let n = unsafe { libc::write(fd, bytes[written..].as_ptr() as *const _, bytes.len() - written) };
            if n < 0 {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err);
            }
            written += n as usize;
        }
        Ok(())
    }

    fn emit_state(fd: i32, pad: &XGamepad, last: &XGamepad) -> io::Result<()> {
        let buttons = pad.buttons.0;
        let prev = last.buttons.0;
        let pairs = [
            (X_A, BTN_SOUTH),
            (X_B, BTN_EAST),
            // Match the kernel xpad driver: Xbox X is BTN_NORTH, Xbox Y is BTN_WEST.
            (X_X, BTN_NORTH),
            (X_Y, BTN_WEST),
            (X_LEFT_SHOULDER, BTN_TL),
            (X_RIGHT_SHOULDER, BTN_TR),
            (X_BACK, BTN_SELECT),
            (X_START, BTN_START),
            (X_GUIDE, BTN_MODE),
            (X_LEFT_THUMB, BTN_THUMBL),
            (X_RIGHT_THUMB, BTN_THUMBR),
        ];
        for (bit, code) in pairs {
            let now = buttons & bit != 0;
            let was = prev & bit != 0;
            if now != was {
                emit(fd, EV_KEY, code, now as i32)?;
            }
        }
        // Linux sticks: negative is up. XInput: positive is up.
        let axes = [
            (ABS_X, pad.thumb_lx as i32, last.thumb_lx as i32),
            (ABS_Y, -(pad.thumb_ly as i32), -(last.thumb_ly as i32)),
            (ABS_RX, pad.thumb_rx as i32, last.thumb_rx as i32),
            (ABS_RY, -(pad.thumb_ry as i32), -(last.thumb_ry as i32)),
            (ABS_Z, pad.left_trigger as i32, last.left_trigger as i32),
            (ABS_RZ, pad.right_trigger as i32, last.right_trigger as i32),
            (
                ABS_HAT0X,
                hat(buttons, X_DPAD_LEFT, X_DPAD_RIGHT),
                hat(prev, X_DPAD_LEFT, X_DPAD_RIGHT),
            ),
            (
                ABS_HAT0Y,
                hat(buttons, X_DPAD_UP, X_DPAD_DOWN),
                hat(prev, X_DPAD_UP, X_DPAD_DOWN),
            ),
        ];
        for (code, now, was) in axes {
            if now != was {
                emit(fd, EV_ABS, code, now)?;
            }
        }
        emit(fd, EV_SYN, 0, SYN_REPORT)
    }

    fn hat(bits: u16, neg: u16, pos: u16) -> i32 {
        let n = bits & neg != 0;
        let p = bits & pos != 0;
        match (n, p) {
            (true, false) => -1,
            (false, true) => 1,
            _ => 0,
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    use super::XGamepad;
    pub struct VirtualPad;
    impl VirtualPad {
        pub fn connect() -> Result<Self, String> {
            Err("Virtual controller is not supported on this OS.".into())
        }
        pub fn update(&mut self, _pad: &XGamepad) -> Result<(), ()> {
            Err(())
        }
        pub fn unplug(&mut self) {}
    }
}

pub use platform::VirtualPad;
