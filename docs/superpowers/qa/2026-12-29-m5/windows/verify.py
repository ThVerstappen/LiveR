"""Recompute Windows QA observations from the accompanying CSV files. Python 3.10+."""
import csv
import json
from itertools import pairwise
from math import ceil
from pathlib import Path
from statistics import mean, median

HERE = Path(__file__).resolve().parent


def rows(name):
    with (HERE / name).open(encoding="utf-8-sig", newline="") as f:
        return list(csv.DictReader(f))


def resources(mode):
    data = rows(mode + ".csv")
    assert len(data) == 301
    start, end = data[0], data[-1]
    hz = int(start["hz"])
    lo, hi = int(start["qpc"]), int(end["qpc"])
    seconds = (hi - lo) / hz
    for i, r in enumerate(data):
        assert int(r["s"]) == i and abs((int(r["qpc"]) - lo) / hz - i) < .1
        assert r["logical"] == "8" and r["ac"] == "1" and r["managers"] == "0"
        assert int(r["layers"]) == (mode != "off")
        assert (int(r["processes"]) > 0) == (mode != "off")
        assert r["foreground"] == ("game" if mode == "paused" else "desktop")
        if mode != "off":
            assert r["manual"] == r["lost"] == r["listed"] == "0"
            assert int(r["fullscreen"]) == int(r["paused"]) == (mode == "paused")
    cpu = 100 * (float(end["cpu_s"]) - float(start["cpu_s"])) / seconds / int(start["logical"])
    peak = max(int(r["rss_bytes"]) for r in data) / 2**20
    print(f"{mode}: {seconds:.6f} s, CPU {cpu:.5f}%, peak working set {peak:.3f} MiB")
    for name in ("3D", "VideoDecode", "all_3D", "all_VideoDecode"):
        print(f"  {name}: {mean(float(r[name]) for r in data[1:]):.4f}%")
    if mode == "paused":
        assert len({(r["frames"], r["decoded"], r["loops"]) for r in data}) == 1
        assert all(float(r[k]) == 0 for r in data[1:] for k in ("3D", "VideoDecode"))
        print("  held at", start["frames"], "presented /", start["decoded"], "decoded")
        trace = rows("paused-trace.csv")
        before = [r for r in trace if int(r["tick"]) < lo][-1]
        assert before["paused"] == "1" and before["frames"] == start["frames"]
        assert before["decoded"] == start["decoded"]
        assert not any(lo <= int(r["tick"]) <= hi for r in trace)
        event = json.loads((HERE / "resume.json").read_text())["minimize_qpc"]
        assert event >= hi
        next_frame = next(r for r in trace if int(r["tick"]) > event and int(r["frames"]) > int(start["frames"]))
        assert int(next_frame["frames"]) == int(start["frames"]) + 1
        displayed = next(int(r["qpc"]) for r in trace if r["qpc"] and int(r["qpc"]) > event
                         and int(r["dxgi"]) > int(start["frames"]) and r["refresh"] == r["sync"])
        print(f"  minimize to first new DXGI id: {(displayed-event)*1000/hz:.3f} ms")
    return lo, hi, hz


def cadence(lo, hi, hz):
    samples = rows("active-trace.csv")
    observed = {}
    for r in samples:
        if not r["qpc"] or r["refresh"] != r["sync"] or not lo <= int(r["qpc"]) < hi:
            continue
        assert r["paused"] == "0"
        stamp = int(r["qpc"])
        assert observed.setdefault(int(r["dxgi"]), stamp) == stamp
    gaps = [b - a for a, b in pairwise(observed.values())]
    assert min(gaps) > 0
    slow = sum(delta * 20 > hz for delta in gaps)
    count = len(observed)
    print(f"QA-01: {count}/9000 unique DXGI ids, {slow}/{len(gaps)} gaps >50 ms "
          f"({100*slow/len(gaps):.4f}%), max {1000*max(gaps)/hz:.3f} ms")
    loops = {int(r["loops"]) for r in samples if lo <= int(r["tick"]) < hi}
    assert max(loops) - min(loops) == 5
    print("  end-of-stream seek count:", max(loops) - min(loops))


def loop_boundaries():
    data = rows("boundaries.csv")
    assert all(0 <= int(r["bit_distance"]) <= 21 and int(r["white_pixels"]) > 0 for r in data)
    assert all(int(a["qpc"]) < int(b["qpc"]) for a, b in pairwise(data))
    for cycle in range(1, 6):
        numbers = [int(r["fixture_number"]) for r in data if int(r["cycle"]) == cycle]
        assert sum((a, b) == (1799, 0) for a, b in pairwise(numbers)) == 1
    print(f"QA-01 loop boundaries: 5/5 transitions from 1799 to 0000, {len(data)} nonblack samples")


def switches(hz):
    data = rows("switches.csv")
    presentation = rows("presentation.csv")
    trace = rows("switch-trace.csv")
    assert len(data) == len(presentation) == 33
    for event, item in zip(data, presentation):
        assert all(event[k] == item[k] for k in (
            "source", "mode", "cycle", "pause_hook", "pause_settled", "resume_hook", "held_frames"
        ))
        group = [r for r in trace if r["source"] == item["source"] and r["mode"] == item["mode"]]
        paused = next(r for r in group if r["tick"] == item["pause_settled"])
        assert paused["paused"] == "1" and paused["frames"] == item["held_frames"]
        assert paused["decoded"] == event["held_decoded"]
        assert paused["listed" if item["mode"] == "windowed" else "fullscreen"] == "1"
        assert all(r["frames"] == paused["frames"] and r["decoded"] == paused["decoded"]
                   for r in group if int(item["pause_settled"]) <= int(r["tick"]) < int(event["resume_request"]))
        displayed = {int(r["dxgi"]): int(r["qpc"]) for r in group if r["dxgi"] and r["refresh"] == r["sync"]}
        held = int(paused["frames"])
        last = int(item["last_display_qpc"])
        if not last:
            # A covered compositor can skip reporting the last submitted id.
            assert held not in displayed and held - 1 in displayed
        else:
            assert displayed[held] == last
        first = min(t for i, t in displayed.items()
                    if i > int(paused["frames"]) and t >= int(event["resume_request"]))
        assert first == int(event["dxgi_qpc"]) == int(item["first_display_qpc"])
    confirmed = [r for r in presentation if int(r["last_display_qpc"])]
    assert len(confirmed) == 31
    stop = max(int(r["pause_settled"]) - int(r["pause_hook"]) for r in presentation)
    last = max(int(r["last_display_qpc"]) - int(r["pause_hook"]) for r in confirmed)
    start = max(int(r["first_display_qpc"]) - int(r["resume_hook"]) for r in presentation)
    print(f"QA-02 from foreground hook: settled {stop*1000/hz:.3f} ms, resume {start*1000/hz:.3f} ms")
    print(f"  last submitted id observed {len(confirmed)}/{len(presentation)}, max {last*1000/hz:.3f} ms")
    for kind in ("video", "gif", "scene"):
        for mode in ("fullscreen", "borderless", "windowed"):
            tests = [r for r in data if r["source"] == kind and r["mode"] == mode]
            required = 1 if mode == "windowed" else 5
            assert sorted(int(r["cycle"]) for r in tests) == list(range(1, required + 1))
            for r in tests:
                assert int(r["held_frames"]) + 1 == int(r["resumed_frames"])
                assert int(r["pause_request"]) <= int(r["pause_settled"]) < int(r["resume_request"])
                assert int(r["resume_request"]) <= int(r["first_submission"])
            pause = max(int(r["pause_settled"]) - int(r["pause_request"]) for r in tests)
            resume = max(int(r["first_submission"]) - int(r["resume_request"]) for r in tests)
            dxgi = [int(r["dxgi_qpc"]) - int(r["resume_request"]) for r in tests if int(r["dxgi_qpc"])]
            print(f"QA-02 {kind} {mode}: {len(tests)} cycles, request to settled <= {pause*1000/hz:.3f} ms, "
                  f"to submission <= {resume*1000/hz:.3f} ms, DXGI {len(dxgi)}/{len(tests)}"
                  + (f" <= {max(dxgi)*1000/hz:.3f} ms" if dxgi else ""))


def manual(hz):
    data = rows("manual-trace.csv")
    for kind in ("video", "gif", "scene"):
        stream = [r for r in data if r["source"] == kind]
        changes = [r for prev, r in pairwise(stream)
                   if prev["manual"] != r["manual"] or prev["listed"] != r["listed"]]
        assert [r["manual"] + r["listed"] for r in changes] == [
            "10", "11", "10", "00", "10", "11", "01", "00"
        ]
        for begin in (0, 4):
            first = int(changes[begin]["tick"])
            end = int(changes[begin + 3]["tick"])
            held = [r for r in stream if first <= int(r["tick"]) < end]
            assert all(r["paused"] == "1" for r in held)
            assert len({(r["frames"], r["decoded"]) for r in held}) == 1
            assert any(int(r["tick"]) >= end and int(r["frames"]) > int(held[0]["frames"]) for r in stream)
        seconds = (int(changes[7]["tick"]) - int(changes[6]["tick"])) / hz
        assert seconds >= 10
        print(f"QA-03 {kind}: game held for {seconds:.3f} s after manual release")


def benchmark():
    summaries, frames, state = rows("game-runs.csv"), rows("game-frames.csv"), rows("game-state.csv")
    assert [r["run"] for r in summaries] == ["pair1A", "pair1B", "pair2B", "pair2A", "pair3A", "pair3B"]
    assert len({r["settings_sha256"] for r in summaries}) == 1
    p95 = {}
    for r in summaries:
        run = r["run"]
        us = sorted(int(f["microseconds"]) for f in frames if f["run"] == run)
        assert len(us) == int(r["frames"]) and min(us) > 0
        assert sum(us) // 1000 == int(r["game_report_ms"])
        samples = [f for f in state if f["run"] == run]
        assert len(samples) == 94 and all(s["game_in_front"] == "1" for s in samples)
        if run.endswith("B"):
            assert all(s["paused"] == "1" for s in samples)
            assert len({(s["frames"], s["decoded"]) for s in samples}) == 1
        else:
            assert all(not s["frames"] and not s["decoded"] for s in samples)
        p95[run] = us[ceil(.95 * len(us))-1]
        assert p95[run] == int(r["p95_us"])
    gains = []
    for n in range(1, 4):
        a, b = p95[f"pair{n}A"], p95[f"pair{n}B"]
        gains.append(100 * (b/a-1))
        print(f"QA-04 {n}: {a/1000:.3f} -> {b/1000:.3f} ms, {gains[-1]:+.3f}%")
    print(f"QA-04 median: {median(gains):+.3f}%")


if __name__ == "__main__":
    resources("off")
    window = resources("active")
    cadence(*window)
    loop_boundaries()
    resources("paused")
    switches(window[2])
    manual(window[2])
    benchmark()
