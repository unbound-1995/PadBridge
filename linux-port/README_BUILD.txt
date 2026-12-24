PadBridge: use your PS4 controller as an Xbox controller

Windows
-------
Requirements: Windows, the ViGEmBus driver, and Rust to build.
Optional: HidHide, if a game sees both controllers (double input).

Build and run:
  cargo run --release
The program is then at target\release\ps4-to-xbox.exe

Linux
-----
This tree also builds a Linux binary from the same 1.0.4 source. See README.md
for packages, uinput, udev rules, and the input group. The cargo output is
target/release/ps4-to-xbox. Name copies of that binary
padbridge-1.0.4-linux-<arch> so they are clearly a Linux build.

Options:
  --minimized   start in the tray (used by "Run at startup")

Code layout:
  main.rs         window, tray behaviour, controller drawing
  bridge.rs       controller input, virtual controller, settings files
  virtual_pad.rs  ViGEmBus (Windows) or uinput (Linux)
  hide_linux.rs   hides the DualShock 4 with evdev grabs (Linux)
  hidhide.rs      HidHide (Windows) or the Linux hide wrapper
  home_view.rs    app shell and shared controls
  home_view/      one file per page
