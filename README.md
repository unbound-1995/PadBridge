# PadBridge: use your PS4 controller as an Xbox controller

PadBridge reads a PS4 DualShock 4 and presents a virtual Xbox 360 controller.

- **Windows:** needs the ViGEmBus driver. The current Windows program is `PadBridge.exe` on the [v1.0.5 release](https://github.com/unbound-1995/PadBridge/releases/tag/v1.0.5). The earlier 1.0.4 Windows program remains on the [v1.0.4 release](https://github.com/unbound-1995/PadBridge/releases/tag/v1.0.4).
- **Linux:** the Linux 1.0.4 program is `padbridge-1.0.4-linux-x86_64` on the [v1.0.4 release](https://github.com/unbound-1995/PadBridge/releases/tag/v1.0.4). Its source is in [`linux-port/`](linux-port/).

## If a game gets double input on Windows

Double input means the game sees both the DualShock 4 and the virtual Xbox 360 controller, so every press happens twice. HidHide hides the DualShock 4 from the game while PadBridge still reads it. HidHide is optional, and it has to be installed separately.

1. Install HidHide from https://github.com/nefarius/HidHide/releases/latest and restart Windows if the installer asks.
2. Open PadBridge.
3. In Settings, turn on **Hide PS4 controller from games**. In 1.0.4 this is off until you turn it on. In 1.0.5 it is on by default.
4. Start the bridge, so the virtual Xbox 360 controller is running.
5. While the bridge is running, PadBridge adds itself to HidHide's allowed apps, adds the DualShock 4 to HidHide's hidden devices, and turns HidHide's hiding on. You do not need to set those up by hand.
6. Restart the game, and Steam if it is open, so they look for controllers again.
7. When you press Stop or quit PadBridge, it undoes only the HidHide changes it made, and the DualShock 4 comes back.

If the game still sees both controllers, check that HidHide is installed, that **Hide PS4 controller from games** is on, and that the bridge is running. Then restart the game again.

## If a game gets double input on Linux

Linux does not use HidHide or ViGEmBus. PadBridge creates the virtual Xbox controller with `/dev/uinput` and hides the DualShock 4 by grabbing its input devices while the bridge is running.

1. Load the virtual-controller driver if it is not already loaded:

   ```
   sudo modprobe uinput
   ```

2. From `linux-port/`, install the included udev rules and add your user to the `input` group, then sign out and back in:

   ```
   sudo cp linux-port/linux/70-padbridge.rules /etc/udev/rules.d/
   sudo udevadm control --reload-rules
   sudo udevadm trigger
   sudo usermod -aG input "$USER"
   ```

3. Close Steam's PlayStation controller support, and any game that already opened the DualShock 4, before you start the bridge.
4. In Settings, turn on **Hide PS4 controller from games**. It is off by default, the same as Windows 1.0.4. Then start the bridge.
5. Restart the game so it looks for controllers again.
6. Press Stop or quit PadBridge to give the DualShock 4 back.

If the dashboard says uinput or hiding is unavailable, the permissions above are missing, or this computer's kernel does not include uinput.

To run the downloaded Linux program:

```
chmod +x padbridge-1.0.4-linux-x86_64
./padbridge-1.0.4-linux-x86_64
```

Build instructions for Linux are in `linux-port/README.md`.

Settings has a **Check for updates** button at the bottom of System & Startup. Update checks look at this repository and follow GitHub redirects to the latest release.

## Code layout

Windows 1.0.4 source is at the root of this repository.

  main.rs         window, tray behaviour, controller drawing
  bridge.rs       controller input, virtual controller, settings files
  home_view.rs    app shell and shared controls
  home_view/      one file per page
  ps4-to-xbox.exe Windows program

Linux 1.0.4 source is in `linux-port/`, including the Linux-only files `virtual_pad.rs`, `hide_linux.rs`, `platform.rs`, `linux_tray.rs`, and `linux/70-padbridge.rules`.

Windows 1.0.5 HidHide-only source is in `windows-1.0.5/`.
