# Reproduce the Linux measurements

Use a clone of [TelegramMessenger/gpui](https://github.com/TelegramMessenger/gpui) with the revision in [base](../base). The scripts use private archives. They leave the clone untouched. Install the Linux build dependencies from the repository and Xvfb, xauth, xdpyinfo, Vulkan lavapipe, Python 3 and GNU time. The scripts expect the Vulkan ICD at `/usr/share/vulkan/icd.d/lvp_icd.json`.

Run the following from the directory containing [effect-pool.patch](../effect-pool.patch). Adjust the CPU pair to two idle cores on the host.

```sh
repo=/path/to/gpui
out=$(mktemp -d)
taskset -c 10,11 ./repro/test "$repo"
taskset -c 10,11 ./repro/build "$repo" "$out"
taskset -c 10,11 ./repro/compare "$out/measurements" "$out/before" "$out/after"
REVERSE=1 taskset -c 10,11 ./repro/compare "$out/measurements" "$out/before" "$out/after"
taskset -c 10,11 ./repro/rss "$out/rss" "$out/before" "$out/after"
python3 -B ./repro/summarize.py "$out/measurements"
```

Use this command to inspect a single example. Each sequence controls one window. The second opens while the first remains open. Each `p` requests the split black and white background and each `e` adds a two-pass blur.

```sh
TRACE_PIXEL=1 ./repro/with-x11 "$out/after" 4096 2160 ppppeeeepppp ppppeeeepppp
```

[pool_window.rs](pool_window.rs) uses a real GPUI application, `Window::paint_backdrop_effect`, a horizontal compute step, a vertical compute step and a draw back to the window. Both 16-bit floating-point RGBA intermediates store the full window. Every pass reads the previous output. [add-observer.py](add-observer.py) registers the example as a one-off Cargo bench with `x11,bench-support`, and adds [window-hook.rs](window-hook.rs) to the private Linux X11 backend. It does not change the WGPU renderer. The observer records metrics on presentation, skipped redraw and window close. It waits for submitted GPU work before measuring live WGPU allocations. With `TRACE_PIXEL=1` it also samples the center pixel via X11. Presentation may still show the previous image on the first sample after a transition, so validation checks the repeated blur and plain frames. Timing runs disable this readback.

Each `TRACE` row contains the event, width, height, bytes in effect textures, bytes in frame copies, total live bytes, allocator reservation, nanoseconds through draw submission, nanoseconds through device completion, center pixel in RGB hex and X11 window ID. All byte counts come from `device.generate_allocator_report()`. The timed interval in this report runs from the call to `renderer.draw` until the device poll returns. It excludes the allocator report and X11 sample. The timing summary excludes skipped draws and window closure.

[compare](compare) runs two blocks in A/B/B/A and B/A/A/B order. The dual-window and below-budget controls check memory and pixels. For timing, 24 passes draw the effect at a fixed size. The analysis discards the first four effects of each process and uses 80 measured samples per variant. The nearest-rank p95 describes this sample. For alternating scenes the pair time adds the effect frame and its following plain frame. [rss](rss) runs the dual-window scenario separately with GNU time around the application process, leaving Xvfb outside that measurement.

The scripts use the optimized Cargo release profile with debug info and LTO disabled, a locked dependency graph and no `test-support`. The environment used for the recorded runs also set `CARGO_NET_OFFLINE=true` after caching dependencies. No profiling counters, private Telegram data, network service or Telegram account are required. This fixture stays outside the production diff because the observed residency is specific to the Vulkan allocator and the X11 presentation lifecycle.
