import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess

direct = Path("crates/gpui_platform_windows/src/direct_write.rs")
fixture = direct.with_name("direct_write_residency_proof.rs")
restore_paths = [str(direct), "Cargo.lock", "crates/gpui_platform_windows/Cargo.toml"]
temp = Path(os.environ["RUNNER_TEMP"])
cargo = ["cargo", "test", "--locked", "--release", "-j2", "-p", "gpui_platform_windows", "--lib"]


def build(revision, label, count_expression):
    subprocess.run(["git", "restore", "--source", revision, "--", *restore_paths], check=True)
    content = direct.read_text(encoding="utf-8")
    needle = "let direct_write_features = unsafe { factory.CreateTypography()? };"
    assert content.count(needle) == 1
    content = content.replace(
        needle,
        needle + "\n        #[cfg(test)]\n        direct_write_residency_proof::CREATED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);",
    )
    direct.write_text(
        content + '\n#[cfg(test)]\n#[path = "direct_write_residency_proof.rs"]\nmod direct_write_residency_proof;\n',
        encoding="utf-8",
    )
    fixture.write_text(
        Path(".github/proof/h22-residency.rs").read_text(encoding="utf-8")
        + f"\nfn resident(fonts: &DirectWriteTextSystem) -> usize {{\n    let state = fonts.state.read();\n    {count_expression}\n}}\n",
        encoding="utf-8",
    )
    result = subprocess.run(
        [*cargo, "--no-run", "--message-format=json-render-diagnostics"],
        stdout=subprocess.PIPE,
        text=True,
        timeout=1100,
        check=True,
    )
    expected = [
        record["executable"]
        for line in result.stdout.splitlines()
        if (record := json.loads(line)).get("reason") == "compiler-artifact"
        and record.get("executable")
        and record["target"]["name"] == "gpui_platform_windows"
    ]
    assert len(expected) == 1, expected
    binary = temp / f"h22-{label}.exe"
    shutil.copyfile(expected[0], binary)
    return binary


def probe(binary, variant_kind, variants, every):
    result = subprocess.run(
        [
            str(binary),
            "direct_write::direct_write_residency_proof::directwrite_typography_residency_proof",
            "--exact",
            "--ignored",
            "--nocapture",
        ],
        env={
            **os.environ,
            "GPUI_H22_VARIANT_KIND": variant_kind,
            "GPUI_H22_VARIANTS": str(variants),
            "GPUI_H22_DISPLAY_EVERY": str(every),
        },
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        check=False,
        text=True,
        timeout=45,
    )
    if result.returncode:
        print(result.stdout)
        result.check_returncode()
    rows = [line.split("H22_METRICS ", 1)[1].split() for line in result.stdout.splitlines() if "H22_METRICS " in line]
    assert len(rows) == 1, result.stdout
    row = rows[0]
    text = [line for line in result.stdout.splitlines() if line.startswith("H22_TEXT ")]
    assert len(text) == 1, result.stdout
    return tuple(map(int, row[:7])) + tuple(row[7:]) + (text[0],)


def main():
    original = build(
        "7f73dec971bfbb0be7742f8819d113a6368c4b44",
        "original",
        "state.fonts.iter().chain(state.emoji_font.get().and_then(Option::as_ref)).map(|font| windows::core::Interface::as_raw(&font.features)).collect::<gpui_util::collections::FxHashSet<_>>().len()",
    )
    candidate = build("bb01b564bb07ea37a6a455c915beae49cbb1571d", "candidate", "state.typography.len()")
    for variant_kind, variants, every in [
        ("features", 32, 1),
        ("features", 256, 1),
        ("features", 2048, 1),
        ("features", 2048, 16),
        ("weight", 256, 1),
    ]:
        groups = [[], []]
        for sample in range(5):
            for index in ([0, 1] if sample % 2 == 0 else [1, 0]):
                label, binary = [("original", original), ("candidate", candidate)][index]
                row = probe(binary, variant_kind, variants, every)
                print(variant_kind, label, sample, *row[:9], flush=True)
                groups[index].append(row)
        assert len({row[7:] for group in groups for row in group}) == 1
        for label, group in zip(["original", "candidate"], groups):
            print("H22_MEDIAN", variant_kind, label, *[statistics.median(row[i] for row in group) for i in range(7)], flush=True)
        assert all(row[2] <= 64 and row[5] == 0 for row in groups[1])
        if variants > 64:
            assert all(row[2] > 64 for row in groups[0])
    failures = {}
    for label, binary in [("original", original), ("candidate", candidate)]:
        print(f"DirectWrite regression suite on {label}", flush=True)
        result = subprocess.run(
            [str(binary), "direct_write::tests::", "--test-threads=1"],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            timeout=240,
        )
        print(result.stdout, flush=True)
        failures[label] = {
            line.split()[1] for line in result.stdout.splitlines() if line.startswith("test ") and line.endswith(" ... FAILED")
        }
        assert (result.returncode == 0 or failures[label]) and "test result:" in result.stdout
        if label == "candidate":
            assert "old_font_ids_recreate_typography_after_many_font_selections ... ok" in result.stdout
    assert failures["candidate"] == failures["original"], failures


if __name__ == "__main__":
    main()
