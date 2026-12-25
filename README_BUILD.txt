PadBridge: use your PS4 controller as an Xbox controller

Requirements: Windows, the ViGEmBus driver, and Rust to build.
Optional: HidHide, if a game sees both controllers (double input).

If a game gets double input on Windows:
  1. Install HidHide from https://github.com/nefarius/HidHide/releases/latest
     and restart Windows if the installer asks.
  2. Open PadBridge.
  3. In Settings, turn on "Hide PS4 controller from games".
     In 1.0.4 this is off until you turn it on.
  4. Start the bridge, so the virtual Xbox 360 controller is running.
  5. PadBridge then allows itself in HidHide, hides the DualShock 4,
     and turns HidHide's hiding on. You do not set that up by hand.
  6. Restart the game, and Steam if it is open.
  7. Stop or quit PadBridge to undo only the HidHide changes it made.
     The DualShock 4 comes back.

  If the game still sees both controllers, check that HidHide is installed,
  that "Hide PS4 controller from games" is on, and that the bridge is running.
  Then restart the game again.

If a game gets double input on Linux:
  Linux does not use HidHide. See README.md for the uinput, udev rule,
  and input-group steps. The Linux 1.0.4 source is in linux-port/.

Build and run:
  cargo run --release
The program is then at target\release\ps4-to-xbox.exe

Options:
  --minimized   start in the tray (used by "Run at startup")

Code layout:
  main.rs         window, tray behaviour, controller drawing
  bridge.rs       controller input, virtual controller, settings files
  home_view.rs    app shell and shared controls
  home_view/      one file per page
  linux-port/     Linux 1.0.4 source
  windows-1.0.5/  Windows 1.0.5 HidHide-only source
