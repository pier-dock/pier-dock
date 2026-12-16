#!/usr/bin/env python3
"""Report Linux memory for Pier and all descendants, including WebKit helpers.

PSS apportions shared pages; USS counts private pages. SwapPss is reported
separately so swapping cannot make a smaller resident set look like a saving.
"""

import argparse
from collections import defaultdict
from pathlib import Path


PROC = Path("/proc")


def processes():
    result = {}
    for entry in PROC.iterdir():
        if not entry.name.isdigit():
            continue
        try:
            status = dict(line.split(":", 1) for line in (entry / "status").read_text().splitlines())
            result[int(entry.name)] = (int(status["PPid"]), status["Name"].strip())
        except (OSError, KeyError, ValueError):
            continue
    return result


def fields(path):
    return {
        key: int(value.split()[0])
        for line in path.read_text().splitlines()
        if ":" in line
        for key, value in [line.split(":", 1)]
    }


def mappings(pid):
    totals = defaultdict(int)
    group = "anonymous / heap / stacks"
    for line in (PROC / str(pid) / "smaps").read_text().splitlines():
        parts = line.split()
        if parts and "-" in parts[0] and ":" not in parts[0]:
            name = parts[5] if len(parts) > 5 else ""
            if "libwebkit" in name or "libjavascriptcore" in name:
                group = "WebKit / JavaScriptCore libraries"
            elif any(part in name.lower() for part in ("libgallium", "libegl", "libglx", "libvulkan", "libgbm", "libdrm")):
                group = "graphics libraries"
            elif name.startswith("/") and not name.startswith(("/dev/", "/memfd:", "/SYSV")):
                group = "other files / libraries"
            elif name and not name.startswith("["):
                group = "shared memory / devices"
            else:
                group = "anonymous / heap / stacks"
        elif line.startswith("Pss:"):
            totals[group] += int(parts[1])
    return totals


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pid", type=int, help="root PID (defaults to the running pier process)")
    args = parser.parse_args()
    snapshot = processes()
    roots = [args.pid] if args.pid else [pid for pid, (_, name) in snapshot.items() if name == "pier"]
    if not roots:
        parser.exit(1, "No running Pier process found. Start a release build or pass --pid.\n")
    selected = set(roots)
    while True:
        children = {pid for pid, (parent, _) in snapshot.items() if parent in selected}
        if children <= selected:
            break
        selected |= children

    print("MiB; RSS includes shared pages, PSS apportions them, USS is private memory.")
    print(f"{'PID':>7} {'Process':<24} {'RSS':>9} {'PSS':>9} {'USS':>9} {'SwapPSS':>9}")
    total = [0] * 4
    groups = defaultdict(int)
    incomplete = False
    for pid in sorted(selected):
        try:
            memory = fields(PROC / str(pid) / "smaps_rollup")
            values = [memory["Rss"], memory["Pss"], memory["Private_Clean"] + memory["Private_Dirty"], memory["SwapPss"]]
            for group, size in mappings(pid).items():
                groups[group] += size
        except (OSError, KeyError, ValueError) as error:
            print(f"{pid}: could not read memory ({error}); totals are incomplete")
            incomplete = True
            continue
        total = [a + b for a, b in zip(total, values)]
        name = snapshot.get(pid, (0, "exited"))[1]
        print(f"{pid:>7} {name:<24}" + "".join(f"{size / 1024:>9.1f}" for size in values))
    print(f"{'TOTAL':>7} {'':24}" + "".join(f"{size / 1024:>9.1f}" for size in total))
    print(f"PSS + proportional swap: {(total[1] + total[3]) / 1024:.1f} MiB")
    print("\nResident PSS by mapping category (not a JavaScript heap profile):")
    for group, size in sorted(groups.items(), key=lambda item: item[1], reverse=True):
        print(f"{size / 1024:>9.1f} MiB  {group}")
    if incomplete:
        parser.exit(1)


if __name__ == "__main__":
    main()
