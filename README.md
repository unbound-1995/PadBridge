PadBridge: use your PS4 controller as an Xbox controller

Requirements: Windows, and the ViGEmBus driver.
Optional: HidHide, if a game sees both controllers (double input).


Code layout:
  main.rs         window, tray behaviour, controller drawing
  bridge.rs       controller input, virtual controller, settings files
  home_view.rs    app shell and shared controls
  home_view/      one file per page
