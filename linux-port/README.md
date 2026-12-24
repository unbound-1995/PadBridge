# PadBridge 1.0.4

PadBridge reads a PS4 DualShock 4 and presents a virtual Xbox 360 controller. This tree is the 1.0.4 source with Linux support added. The crate stays `ps4-to-xbox` and the version stays `1.0.4`. The UI still calls the app PadBridge.

Windows behavior, defaults, and UI match the original 1.0.4 build. Linux uses the same mapping, dashboard, controller test, settings, profiles, and lightbar studio.

The Linux release binary is named `padbridge-1.0.4-linux-<arch>` so it is not confused with the Windows `.exe`.

## What the bridge does

- Reads DualShock 4 USB (`05C4`, `09CC`) and wireless adapter (`0BA0`) reports over HID
- Maps sticks, triggers, and buttons to a virtual Xbox 360 pad
- Applies deadzones, stick swap, Y invert, face-button swap, touchpad mapping, and per-button remaps
- Drives the light bar and shows battery
- Hides the physical DualShock 4 when **Hide PS4 controller from games** is on (off by default, same as Windows 1.0.4)
- Keeps tray and launch-at-login where the OS allows it

Settings live in `%APPDATA%\PS4toXbox` on Windows and `$XDG_CONFIG_HOME/PS4toXbox` (usually `~/.config/PS4toXbox`) on Linux.

## Windows

Requirements: Windows, the ViGEmBus driver, and Rust to build. Optional: HidHide, if a game sees both controllers.

```
cargo run --release
```

The program is `target\release\ps4-to-xbox.exe`. See `README_BUILD.txt`.

## Linux build

Install a current stable Rust toolchain and the native libraries GPUI, HID, and the tray need. On Ubuntu / Debian:

```
sudo apt update
sudo apt install build-essential pkg-config libfontconfig-dev \
  libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev \
  libvulkan1 libudev-dev libdbus-1-dev libx11-dev
```

GPUI draws with Vulkan, so the machine also needs a working Vulkan driver.

Then:

```
cargo build --release
```

The Linux cargo output is `target/release/ps4-to-xbox`. To keep a clearly named copy:

```
mkdir -p dist
cp target/release/ps4-to-xbox dist/padbridge-1.0.4-linux-$(uname -m)
```

Run it from a graphical session:

```
./dist/padbridge-1.0.4-linux-$(uname -m)
./dist/padbridge-1.0.4-linux-$(uname -m) --minimized
```

## Linux runtime

Linux does not use ViGEmBus or HidHide.

- Virtual controller: `/dev/uinput`, presented as `Microsoft X-Box 360 pad` (`045e:028e`)
- DualShock 4 input and light bar: hidraw through hidapi
- Hiding: exclusive `EVIOCGRAB` on the pad's event devices, plus permission hiding of its hidraw / event / js nodes when this process is allowed to change those modes
- Tray: StatusNotifierItem over D-Bus
- Launch at login: `~/.config/autostart/ps4-to-xbox.desktop`

Load uinput if needed:

```
sudo modprobe uinput
```

Install the included udev rules, add your user to `input`, then sign out and back in:

```
sudo cp linux/70-padbridge.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo udevadm trigger
sudo usermod -aG input "$USER"
```

Without those permissions the dashboard reports that uinput is unavailable, and hiding the DualShock 4 can fail.

Close Steam's PlayStation controller support, or any game that already opened the DualShock 4, before starting the bridge if hiding fails.

## Options

- `--minimized` starts in the tray when "Minimize & close to system tray" is on

## Code layout

- `main.rs` window, tray behaviour, controller drawing
- `bridge.rs` controller input, mapping, settings files
- `virtual_pad.rs` ViGEmBus on Windows, uinput on Linux
- `hide_linux.rs` Linux DualShock 4 hide / restore
- `hidhide.rs` HidHide on Windows, Linux hide wrapper
- `platform.rs` Linux single-instance, startup, window hide
- `linux_tray.rs` Linux tray
- `home_view.rs` app shell and shared controls
- `home_view/` one file per page
