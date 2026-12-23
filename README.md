# Scrolling from the end of a GPUI list

I ran this window on Linux X11 under Xvfb with Mesa software rendering. The window contains ten 20 px rows in a 100 px viewport. On the second frame the program calls `scroll_to_end()` followed by `scroll_by(px(-30.))` in the same render. The callback prints the resulting logical scroll offset.

Copy [scroll.rs](scroll.rs) to `crates/gpui/examples/scroll.rs` and run `cargo run -p gpui --example scroll` from the workspace on each revision.

| Revision | First row | Offset in row | Capture |
| --- | --- | --- | --- |
| 7f73dec971bf | 5 | 0 px | [Before](before.png) |
| de655763a9cd | 3 | 10 px | [After](after.png) |
