# Container queries and reserved scrollbar space

Both panels have 328 px inside their padding and borders. Each reserves 18 px for a vertical scrollbar. The layout switches to two columns at 312 px. The upper panel measures the query itself and the lower one measures a child of a scrolling div. Both should report 310 px.

Copy [the example](gutter.rs) into `crates/gpui/examples/` and run `cargo run -p gpui --example gutter` from the repository root. Both captures use the X11 backend on Linux with Xvfb and Mesa software rendering.

The two builds are `7f73dec971bfbb0be7742f8819d113a6368c4b44` and `1fd4e16567d6b27e23301eb76e57fdc7085b40c5`.
