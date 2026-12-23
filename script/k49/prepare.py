from pathlib import Path

renderer = Path("crates/gpui_renderer_wgpu/src/wgpu_renderer.rs")
source = renderer.read_text()

counts = """#[cfg(feature = "k49-count")]
static K49_GLOBAL_WRITES: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

"""
proof_methods = """    #[cfg(feature = "bench-support")]
    pub fn k49_set_reuse(&mut self, reuse: bool) {
        self.core.resources.k49_reuse = reuse;
        self.core.resources.uploaded_globals = None;
    }

    #[cfg(feature = "bench-support")]
    pub fn k49_assert_lavapipe(&self) {
        let adapter = &self.core.adapter_info;
        println!("adapter: {adapter:?}");
        assert_eq!(adapter.backend, wgpu::Backend::Vulkan);
        assert_eq!(adapter.device_type, wgpu::DeviceType::Cpu);
        assert!(adapter.name.contains("llvmpipe"));
    }

    #[cfg(feature = "bench-support")]
    pub fn k49_read_image(&mut self) -> anyhow::Result<gpui::BgraImage> {
        self.read_image()
    }

    #[cfg(feature = "bench-support")]
    pub fn k49_wait(&mut self) -> anyhow::Result<()> {
        self.core.resources.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(30)),
        }).map_err(|error| anyhow::anyhow!("GPU poll: {error}"))?;
        self.check_gpu_errors()
    }

    #[cfg(feature = "k49-count")]
    pub fn k49_writes(&self) -> usize {
        K49_GLOBAL_WRITES.load(std::sync::atomic::Ordering::Relaxed)
    }

"""
anchor = '#[cfg(all(not(target_family = "wasm"), any(test, feature = "headless-renderer")))]\nimpl WgpuHeadlessRenderer {\n'
assert source.count(anchor) == 1
source = source.replace(anchor, counts + anchor + proof_methods)

prefix = "            "
write = "            self.queue.write_buffer(&self.globals_buffer, 0, &bytes);"
if write not in source:
    prefix = "        "
    write = """        self.resources().queue.write_buffer(
            &self.resources().globals_buffer,
            0,
            bytemuck::bytes_of(&globals),
        );"""
assert source.count(write) == 1
count_call = (
    prefix + '#[cfg(feature = "k49-count")]\n'
    + prefix + "K49_GLOBAL_WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n"
)
source = source.replace(write, count_call + write)
replacements = {
    "    globals_buffer: wgpu::Buffer,": "    globals_buffer: wgpu::Buffer,\n    k49_reuse: bool,",
    "                uploaded_globals: None,": "                uploaded_globals: None,\n                k49_reuse: true,",
    "        if self.uploaded_globals != Some(bytes) {": "        if !self.k49_reuse || self.uploaded_globals != Some(bytes) {",
    "            self.uploaded_globals = Some(bytes);": "            if self.k49_reuse {\n                self.uploaded_globals = Some(bytes);\n            }",
}
for old, new in replacements.items():
    assert source.count(old) == 1, old
    source = source.replace(old, new)
renderer.write_text(source)
