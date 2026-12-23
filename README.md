PadBridge: use your PS4 controller as an Xbox controller

Requirements: Windows, the ViGEmBus driver, and Rust to build.
Optional: HidHide, if a game sees both controllers (double input).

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
