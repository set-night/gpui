from pathlib import Path


def instrument(file, *replacements):
    path = Path("crates/gpui_renderer_wgpu/src") / file
    source = path.read_text()
    for before, after in replacements:
        assert source.count(before) == 1, before
        source = source.replace(before, after)
    path.write_text(source)


instrument(
    "wgpu_context.rs",
    (
        "        if bgra_features.allowed_usages.contains(required_usages) {",
        """        if std::env::var_os("K50_RGBA").is_some() {
            anyhow::ensure!(rgba_features.allowed_usages.contains(required_usages), "K50: RGBA unsupported");
            eprintln!("K50 adapter={:?} forced=RGBA", adapter.get_info());
            return Ok(wgpu::TextureFormat::Rgba8Unorm);
        }
        eprintln!("K50 adapter={:?} forced=no", adapter.get_info());
        if bgra_features.allowed_usages.contains(required_usages) {""",
    ),
)
instrument(
    "wgpu_atlas.rs",
    (
        "        textures.shrink_staging_buffers();",
        """        let strip = &mut textures.image_strip;
        let peak = strip.frame_peak_bytes;
        let growths = std::mem::take(&mut strip.probe_growths);
        let strip_uploads = std::mem::take(&mut strip.probe_uploads);
        let cap_before = strip.capacity_bytes();
        textures.shrink_staging_buffers();
        let strip = &textures.image_strip;
        eprintln!(
            "K50 frame format={:?} peak={} before={} after={} len={} low={} growths={} strip_uploads={} image_bytes={} textures={} dropped={}",
            textures.color_texture_format, peak, cap_before, strip.capacity_bytes(), strip.bytes().len(),
            strip.retention.low_usage_frames, growths, strip_uploads, textures.live_image_bytes,
            textures.live_textures, textures.dropped_texture_count,
        );""",
    ),
    (
        "    pixels: Vec<[u8; 4]>,\n    frame_peak_bytes: usize,",
        "    pixels: Vec<[u8; 4]>,\n    probe_growths: usize,\n    probe_uploads: usize,\n    frame_peak_bytes: usize,",
    ),
    (
        "            if format == wgpu::TextureFormat::Rgba8Unorm {\n                strip.pixels",
        "            let old_capacity = strip.capacity_bytes();\n            if format == wgpu::TextureFormat::Rgba8Unorm {\n                strip.pixels",
    ),
    (
        "            strip.record_peak();",
        "            strip.probe_growths += usize::from(strip.capacity_bytes() != old_capacity);\n            strip.record_peak();",
    ),
    (
        "                texture.write_texture(queue, bounds, bytes, pitch);",
        "                texture.write_texture(queue, bounds, bytes, pitch);\n                self.probe_uploads += 1;",
    ),
)
