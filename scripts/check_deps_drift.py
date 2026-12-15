#!/usr/bin/env python3
import re
import sys
from collections import defaultdict

PINNED_REVS = {
    "github.com/storytold/craft-libs": "823197fcff9ec689f6e09abca9d6976f64f06f84",
    "github.com/storytold/egui": "dab3e05b3ee4636814834c5d846e12ebcf133dc6",
    "github.com/storytold/winit": "60d49bec0ab21a0f085dd0f89587771d42fdeda4",
}

def parse_lockfile(path):
    with open(path, "r", encoding="utf-8") as f:
        text = f.read()
    repo_revs = defaultdict(set)
    pkg_revs = defaultdict(set)
    for block in text.split("[[package]]")[1:]:
        m_name = re.search(r'^name\s*=\s*"([^"]+)"', block, re.M)
        m_src = re.search(r'^source\s*=\s*"([^"]+)"', block, re.M)
        if not m_name or not m_src:
            continue
        name = m_name.group(1)
        src = m_src.group(1)
        if not src.startswith("git+"):
            continue
        base = src[4:].split("#")[0].split("?")[0].rstrip("/")
        if base.endswith(".git"):
            base = base[:-4]
        rev = src.split("#")[1] if "#" in src else ""
        repo_revs[base].add(rev)
        pkg_revs[(base, name)].add(rev)
    return repo_revs, pkg_revs

def main():
    lock_path = sys.argv[1] if len(sys.argv) > 1 else "Cargo.lock"
    repo_revs, pkg_revs = parse_lockfile(lock_path)
    errors = []

    for (repo, pkg), revs in sorted(pkg_revs.items()):
        if len(revs) > 1:
            errors.append(f"DUPLICATE_PKG_REV: {pkg} ({repo}) has {len(revs)} revs: {sorted(r[:12] for r in revs)}")

    for repo, revs in sorted(repo_revs.items()):
        if "winprint.rs" in repo:
            continue
        if len(revs) > 1:
            errors.append(f"DUPLICATE_REPO_REV: {repo} has {len(revs)} revs: {sorted(r[:12] for r in revs)}")

    for suffix, expected in PINNED_REVS.items():
        matched = [r for k, r in repo_revs.items() if k.endswith(suffix)]
        for revs in matched:
            if revs != {expected}:
                errors.append(f"PIN_MISMATCH: {suffix} expected {expected[:12]}, got {sorted(r[:12] for r in revs)}")

    if errors:
        for e in errors:
            print(f"[FAIL] {e}")
        sys.exit(1)
    print(f"[OK] {lock_path}: khong phat hien troi rev hoac trung lap git rev.")

if __name__ == "__main__":
    main()
