# GPUI examples on Linux

Each example is independent. The reference revision is `7f73dec971bfbb0be7742f8819d113a6368c4b44`. Copy a file into `crates/gpui/examples/` and use the corresponding command at the root of the project. The first two use a test app. The other two open X11 windows.

- `cargo run -p gpui --features test-support --example replace_observer` prints the delivery order when replacing an entity observer and a global observer. A normalizer maps 12 to 10. The new observer should receive 10 once. A separate update sends 7.
- `cargo run -p gpui --features test-support --example lower_animation_cap` reduces an animation from 10 to 4 FPS at 50 ms. Its next requested frame should be at 300 ms. The second run adds an 8 FPS sibling with its own 125 ms deadline.
- `cargo run -p gpui --example zoom_axis` opens a window. Maximize it vertically only in Openbox, then click Zoom. The window should occupy both axes. The app logs bounds and maximization.
- `cargo run -p gpui --example replace_window` closes the last window from another window's close handler. Watch for `auto-closing replacement` before the application exits. Try `-- --no-replacement` or `-- --refuse` for the control runs.
