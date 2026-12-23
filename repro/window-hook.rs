impl X11Window {
    fn trace_memory(&self, state: &X11WindowState, kind: &str, start: std::time::Instant) {
        let context = state.probe_context.borrow();
        let device = &context.as_ref().unwrap().device;
        let submit_ns = start.elapsed().as_nanos();
        device
            .poll(gpui_renderer_wgpu::wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(std::time::Duration::from_secs(30)),
            })
            .unwrap();
        let complete_ns = start.elapsed().as_nanos();
        let report = device.generate_allocator_report().unwrap();
        let bytes = |label: &str| {
            report
                .allocations
                .iter()
                .filter(|a| a.name == label)
                .map(|a| a.size)
                .sum::<u64>()
        };
        let width = f32::from(state.bounds.size.width) as u32;
        let height = f32::from(state.bounds.size.height) as u32;
        let pixel = if kind == "closed" || std::env::var_os("TRACE_PIXEL").is_none() {
            String::from("-")
        } else {
            self.0
                .xcb
                .get_image(
                    xproto::ImageFormat::Z_PIXMAP,
                    self.0.x_window,
                    (width / 2) as i16,
                    (height / 2) as i16,
                    1,
                    1,
                    u32::MAX,
                )
                .ok()
                .and_then(|msg| msg.reply().ok())
                .and_then(|reply| {
                    reply
                        .data
                        .get(..3)
                        .map(|b| format!("{:02x}{:02x}{:02x}", b[2], b[1], b[0]))
                })
                .unwrap_or_else(|| "hidden".to_string())
        };
        eprintln!(
            "TRACE {kind} {width} {height} {} {} {} {} {submit_ns} {complete_ns} {pixel} {}",
            bytes("effect_texture"),
            bytes("effect_snapshot"),
            report.total_allocated_bytes,
            report.total_reserved_bytes,
            self.0.x_window
        );
    }
}
