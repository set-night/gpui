# An image with two percentage dimensions

Run this standalone example in a GPUI checkout on Linux with X11. Copy [percentage_image.rs](percentage_image.rs) to `crates/gpui/examples/percentage_image.rs` and run `cargo run -p gpui --example percentage_image`.

Both sides use the same 96 × 64 in-memory image and request the full width and height. The left panel measures it as a root at minimum content size. The right panel gives it a fixed 96 × 64 parent.

* [Before on 7f73dec9](before.png)
* [After on ad5c12b1](after.png)

These are captures of a 400 × 240 GPUI window on Xvfb with Mesa software rendering.
