"""Check the Windows notice snapshot and block release on lockfile drift."""
import hashlib
import json
import re
from pathlib import Path


def check():
    digest = lambda s: hashlib.sha256(s.encode()).hexdigest()
    expected = json.loads(Path("security/notice-inputs.json").read_bytes())
    for path in ("pnpm-lock.yaml", "src-tauri/Cargo.lock", "THIRD_PARTY_NOTICES.txt",
                 "patches/monaco-editor@0.58.0.patch", "vendor/tauri-plugin-opener/Cargo.toml"):
        if digest(Path(path).read_text(encoding="utf8")) != expected[path]:
            raise ValueError(f"Refresh the Windows notices for {path}")
    notices = Path("THIRD_PARTY_NOTICES.txt").read_text(encoding="utf8")
    header, *parts = re.split(r"(?m)^--- ([0-9a-f]{64}) ---\n", notices)
    bodies = dict(zip(parts[::2], parts[1::2]))
    refs = set(re.findall(r"(?m) -> ([0-9a-f]{64})$", header))
    if not refs or refs != bodies.keys() or len(parts) != len(refs) * 2:
        raise ValueError("Missing, duplicated or orphaned notice")
    for key, text in bodies.items():
        if digest(text.rstrip("\n")) != key:
            raise ValueError(f"Notice hash mismatch for {key}")
    entries = header.split("no final newline.")[1].split("\n\n")[1:]
    entries = [s for s in entries if s.strip()]
    if len(entries) != expected["entries"] or any(" -> " not in s for s in entries):
        raise ValueError("Incomplete notice list")
    print(f"Verified {len(entries)} entries and {len(refs)} license and notice texts")


if __name__ == "__main__":
    check()
