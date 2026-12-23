# A search match on a faded line

Both samples first fade a line of text and then apply an opaque blue highlight to a word. The left sample styles the text one operation at a time. The right uses combine_highlights with the same two ranges. Compare the opacity of the blue word.

Copy [the example](highlight_order.rs) into `crates/gpui/examples/` and run `cargo run -p gpui --example highlight_order` from the repository root. Both captures use the X11 backend on Linux with Xvfb and Mesa software rendering.

The two builds are `7f73dec971bfbb0be7742f8819d113a6368c4b44` and `d36b77b066312713cd67b789582a667c1507143a`.
