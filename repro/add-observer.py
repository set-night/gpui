from pathlib import Path
directory = Path(__file__).parent
source = Path('crates/gpui_platform_linux/src/linux/x11/window.rs')
text = source.read_text()
for a, b in [
    ('    renderer: Option<WgpuRenderer>,', '    renderer: Option<WgpuRenderer>,\n    probe_context: gpui_renderer_wgpu::GpuContext,'),
    ('WgpuRenderer::new(gpu_context, &raw_window,', 'WgpuRenderer::new(gpu_context.clone(), &raw_window,'),
    ('                renderer: Some(renderer),', '                renderer: Some(renderer),\n                probe_context: gpu_context,'),
    ('impl Drop for X11Window {', (directory / 'window-hook.rs').read_text() + '\nimpl Drop for X11Window {'),
    ('        state.renderer.take();', '        state.renderer.take();\n        self.trace_memory(&state, "closed", std::time::Instant::now());'),
    ('            return gpui::DrawOutcome::Unchanged;', '            self.trace_memory(&state, "unchanged", std::time::Instant::now());\n            return gpui::DrawOutcome::Unchanged;'),
    ('        let presented = renderer.draw(scene);', '        let start = std::time::Instant::now();\n        let presented = renderer.draw(scene);'),
    ('        if presented {\n            gpui::DrawOutcome::Presented', '        if presented {\n            self.trace_memory(inner, if scene.has_effects() { "effect" } else { "plain" }, start);\n            gpui::DrawOutcome::Presented')
]:
    assert text.count(a) == 1, a
    text = text.replace(a, b)
source.write_text(text)
manifest = Path('crates/gpui_platform/Cargo.toml')
manifest.write_text(manifest.read_text() + '\n[[bench]]\nname = "pool_window"\nharness = false\nrequired-features = ["bench-support", "x11"]\n')
Path('crates/gpui_platform/benches/pool_window.rs').write_bytes((directory / 'pool_window.rs').read_bytes())
