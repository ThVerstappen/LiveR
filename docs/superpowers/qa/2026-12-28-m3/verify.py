"""Recompute the M3 tables from the committed counters, without a GPU or media SDK."""

import csv
import re
from itertools import pairwise
from pathlib import Path

ROOT = Path(__file__).resolve().parent


def read(name):
    with (ROOT / name).open(encoding="utf-8-sig", newline="") as source:
        return list(csv.DictReader(source))


def resources(name):
    rows = read(name)
    assert len(rows) == 301, name
    win = "qpc" in rows[0]
    seconds = [float(r["elapsed" if win else "elapsed_s"]) for r in rows]
    span = seconds[-1] - seconds[0]
    assert abs(span - 300) < 0.1 and all(a < b for a, b in pairwise(seconds)), name
    if win:
        assert all(r["logical"] == "8" and r["ac"] == "1" for r in rows)
        cpu = float(rows[-1]["cpu_s"]) - float(rows[0]["cpu_s"])
        peak = max(int(r["rss_bytes"]) for r in rows) / 2**20
    else:
        cpu = (int(rows[-1]["cpu_ticks"]) - int(rows[0]["cpu_ticks"])) / 100
        peak = max(int(r["rss_kib"]) for r in rows) / 1024
    print(f"{name}  {span:.6f} s  CPU {100 * cpu / span / 8:.6f}%  RSS {peak:.4f} MiB")
    return rows


def cadence(name, timestamps, hz):
    intervals = [b - a for a, b in pairwise(timestamps)]
    assert min(intervals) > 0
    late = sum(20 * ticks > hz for ticks in intervals)
    print(f"{name}  {len(timestamps)} frames  {late}/{len(intervals)} over 50 ms"
          f" ({100 * late / len(intervals):.6f}%)")


def check_pause(filename, reason):
    lines = (ROOT / filename).read_text(encoding="utf-8").splitlines()
    start = next(i for i, s in enumerate(lines) if f"s {reason} " in s)
    end = next(i for i, s in enumerate(lines) if i > start and "s Playing " in s)
    counts = {re.search(r"frames=(\d+) decoded=(\d+)", s).groups() for s in lines[start:end + 1]}
    assert len(counts) == 1 and not any(" presented " in s for s in lines[start:end])
    presented, decoded = map(int, counts.pop())
    assert 0 < presented <= decoded and f"frames={presented + 1} " in lines[end + 1]
    print(f"{filename}  held at {presented} presented / {decoded} decoded")



win = resources("windows/active.csv")
assert all(r["state"] == "Playing" for r in win)
lo, hi = (int(win[i]["qpc"]) for i in (0, -1))
hz = int(win[0]["hz"])
dxgi = {}
log = (ROOT / "windows/frames.txt").read_text(encoding="utf-8")
for match in re.finditer(r"dxgi=(\d+) refresh=(\d+) sync=(\d+) qpc=(\d+)", log):
    number, refresh, sync, qpc = map(int, match.groups())
    if lo <= qpc < hi and refresh == sync:
        assert dxgi.setdefault(number, qpc) == qpc
cadence("DXGI", list(dxgi.values()), hz)
print("DXGI loop gaps (ms)", [(dxgi[n + 1] - dxgi[n]) * 1000 / hz for n in range(1800, 9001, 1800)])
paused = resources("windows/paused.csv")
assert all(r["state"] == "Paused" for r in paused)
assert all(float(r["3D"]) == float(r["VideoDecode"]) == 0 for r in paused[1:])
check_pause("windows/paused.txt", "Paused")
check_pause("windows/game.txt", "Game")
assert all(r["state"] == "Game" for r in read("windows/game-partial.csv"))
assert all(r["processes"] == "0" for r in resources("windows/exited.csv"))

linux = resources("linux/active.csv")
lo, hi = (int(linux[i]["monotonic_ns"]) for i in (0, -1))
seen = []
for row in read("linux/frames.csv"):
    frame, stamp = int(row["fixture_frame"]), int(row["monotonic_ns"])
    assert 0 <= frame < 1800 and lo <= stamp < hi
    assert int(row["hamming_distance"]) <= 21 and int(row["bright_samples"]) > 0
    if not seen or seen[-1][0] != frame:
        seen.append((frame, stamp))
cadence("Sway", [t for _, t in seen], 10**9)
gaps = [(b - a) / 10**6 for (f, a), (g, b) in pairwise(seen) if f == 1799 and g == 0]
assert len(gaps) == 5
print("Sway loop gaps (ms)", gaps)
resources("linux/paused.csv")
assert all(r["live_processes"] == "0" for r in resources("linux/off.csv"))
