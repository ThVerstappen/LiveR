"""Recalculate LiveR M5 results from the saved Sway and /proc observations."""
import csv
import sys
from math import ceil
from statistics import median
from pathlib import Path

ROOT = Path(__file__).resolve().parent


def rows(name):
    with (ROOT / name).open(encoding="utf-8", newline="") as source:
        return [list(map(int, row)) for row in list(csv.reader(source))[1:]]


def samples(mode):
    data = rows(f"{mode}.csv")
    assert len(data) == 301
    for index, record in enumerate(data):
        assert record[0] == index
        assert record[4] == (mode != "off")
        assert abs((record[1] - data[0][1]) / 1e9 - index) < .1
    start, end = data[0], data[-1]
    elapsed = (end[1] - start[1]) / 1e9
    cpu = 100 * (end[2] - start[2]) / 100 / 8 / elapsed
    rss = max(row[3] for row in data) / 1024
    print(f"{mode}: {elapsed:.6f} s, {cpu:.4f}% CPU, {rss:.4f} MiB RSS")
    if mode == "paused":
        assert len({tuple(row[7:]) for row in data}) == 1
        print("  fixed frames / decoded / loops", start[7:])
    return start[1], end[1]


def frames(begin, end):
    data = rows("active-frames.csv")
    assert all(begin <= t < end and 0 <= i < 1800 and d <= 21 for t, i, d in data)
    pairs = list(zip(data, data[1:]))
    gaps = [(b[0] - a[0]) / 1e6 for a, b in pairs]
    assert min(gaps) > 0
    assert all(a[1] != b[1] for a, b in pairs)
    slow = sum(ms > 50 for ms in gaps)
    count = len(data)
    print(f"QA-01: {count}/9000 observed, {(9000-count)/90:.4f}% missing")
    print(f"  {slow}/{len(gaps)} gaps over 50 ms ({100*slow/len(gaps):.4f}%), max {max(gaps):.3f} ms")
    print("  loop transitions", [(a[1], b[1]) for a, b in pairs if a[1] > b[1]])


def transitions():
    for source in ("video", "gif", "scene"):
        with (ROOT / f"{source}-transition.csv").open(encoding="utf-8", newline="") as data:
            records = list(csv.DictReader(data))
        assert len(records) == 10
        for mode in ("fullscreen", "borderless"):
            trials = sorted(int(r["iteration"]) for r in records if r["mode"] == mode)
            assert trials == [1, 2, 3, 4, 5]
        for row in records:
            assert int(row["resumed_frames"]) > int(row["paused_frames"])
            for start, end, duration in (("focus_ns", "paused_ns", "pause_ms"),
                                         ("desktop_ns", "submitted_ns", "resume_ms")):
                elapsed = (int(row[end]) - int(row[start])) / 1e6
                assert abs(elapsed - float(row[duration])) < .001
        pause = max(float(r["pause_ms"]) for r in records)
        resume = max(float(r["resume_ms"]) for r in records)
        print(f"QA-02 {source}: max pause {pause:.3f} ms, max resume {resume:.3f} ms")


def game():
    with (ROOT / "game-frames.csv").open(encoding="utf-8", newline="") as data:
        records = list(csv.DictReader(data))
    changes = []
    for pair in ("1", "2", "3"):
        p95 = []
        for run in ("A", "B"):
            frames = [r for r in records if r["pair"] == pair and r["run"] == run]
            assert [int(r["frame"]) for r in frames] == list(range(1, len(frames)+1))
            for a, b in zip(frames, frames[1:]):
                delta = float(b["commit_ms"]) - float(a["commit_ms"])
                assert abs(delta - float(b["gap_ms"])) < .001
            gaps = sorted(float(r["gap_ms"]) for r in frames if r["in_race"] == "1")
            assert len(gaps) > 20 and gaps[0] > 0
            p95.append(gaps[ceil(.95 * len(gaps))-1])
        changes.append(100 * (p95[1] / p95[0] - 1))
        print(f"QA-04 pair {pair}: {p95} ms, change {changes[-1]:+.3f}%")
    print(f"  median {median(changes):+.3f}%")


if __name__ == "__main__":
    if len(sys.argv) > 1:
        ROOT = ROOT / sys.argv[1]
    samples("off")
    frames(*samples("active"))
    samples("paused")
    transitions()
    game()
