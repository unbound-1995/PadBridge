PadBridge: use your PS4 controller as an Xbox controller

Requirements: Windows, the ViGEmBus driver, HidHide to hide the controller, and Rust to build.
Hiding the controller: "Hide PS4 controller from games" in Settings is on by
default in this build. Settings saved by an earlier version are switched on
once; after that, turning it off is remembered.
While the bridge runs (the virtual Xbox 360 controller exists) and hiding is
on, PadBridge uses HidHide: it adds PadBridge to HidHide's allowed apps, adds
the DualShock 4 to HidHide's hidden devices, and turns HidHide's hiding on.
PadBridge does not open the controller exclusively. Only those HidHide
additions are undone when you press Stop or quit, so the controller comes
back. If HidHide is not installed, PadBridge still runs and the dashboard
says the controller is not hidden.

Build and run:
  cargo run --release
The program is then at target\release\padbridge.exe

Options:
  --minimized   start in the tray (used by "Run at startup")

Code layout:
  main.rs         window, tray behaviour, controller drawing
  bridge.rs       controller input, virtual controller, settings files
  hidhide.rs      drives HidHide to hide the DualShock 4 (Windows)
  home_view.rs    app shell and shared controls
  home_view/      one file per page
