#!/usr/bin/env python3
"""Measures how steadily ritititi-display refreshes the LED panel. Read-only; run it on the Pi.

The LED on-times are timed by hardware, the time between them by the driver's refresh thread. When
that thread is slowed so much that a frame takes longer than planned, the panel is dark for the
extra time and the whole picture is dimmer. This script watches the thread from outside and
reports frame timing, dips in brightness, and what the system did during the dips (process
starts, Wi-Fi, SD card, interrupts on the display's core).

    python3 -I refresh-sampler.py [seconds] [fixed-hz]

    seconds   how long to measure (default 120)
    fixed-hz  the driver's refresh_rate, if the display runs at a fixed rate below what it could
              reach (display/src/panel.rs, REFRESH_RATE). Then the thread sleeps once per frame.
              Leave it out for the driver's defaults (11 bit planes from 130 ns, no fixed rate):
              then the thread sleeps once per row pair, 32 times per frame, and every slowdown
              stretches the frame.

It needs no root and nothing installed:
    ssh <pi> 'python3 -I - 180 120' < spike/display-test/refresh-sampler.py
Process starts on the Pi disturb the display, so run nothing else there meanwhile.
Background: docs/SPIKE.md, "Display: brief dimming".
"""
import os
import sys
import time

seconds = float(sys.argv[1]) if len(sys.argv) > 1 else 120.0
fixed_hz = float(sys.argv[2]) if len(sys.argv) > 2 else None
NAPS_PER_FRAME = 32  # without a fixed rate: one sleep per row pair of the 64x64 panel


def refresh_thread():
    """The (pid, tid) of the display's thread that runs with SCHED_FIFO."""
    for pid in filter(str.isdigit, os.listdir("/proc")):
        try:
            if not open(f"/proc/{pid}/comm").read().startswith("ritititi-displa"):
                continue
            for tid in os.listdir(f"/proc/{pid}/task"):
                stat = open(f"/proc/{pid}/task/{tid}/stat").read().rsplit(")", 1)[1].split()
                if stat[38] == "1":  # field 41, the scheduling policy: 1 is SCHED_FIFO
                    return int(pid), int(tid)
        except OSError:
            continue
    sys.exit("ritititi-display is not running")


def counters():
    """System counters that may explain a dip. Keys with '3' are for CPU 3, the display's core."""
    d = {}
    for line in open("/proc/interrupts"):
        f = line.split()
        if len(f) > 5 and f[0].endswith(":") and f[1].isdigit() and f[4].isdigit():
            name = f[-1] if f[0][0].isdigit() else f[0][:-1]
            d["irq3." + name] = d.get("irq3." + name, 0) + int(f[4])
    for line in open("/proc/softirqs"):
        f = line.split()
        if len(f) > 4 and f[0].endswith(":"):
            d["softirq3." + f[0][:-1]] = int(f[4])
    for line in open("/proc/stat"):
        if line.startswith("processes "):
            d["new tasks"] = int(line.split()[1])
    for line in open("/proc/diskstats"):
        f = line.split()
        if f[2] == "mmcblk0":
            d["sd sectors"] = int(f[5]) + int(f[9])
    for line in open("/proc/net/dev"):
        if "wlan0" in line:
            f = line.split(":")[1].split()
            d["wifi kB"] = (int(f[0]) + int(f[8])) // 1024
    return d


pid, tid = refresh_thread()
os.sched_setaffinity(0, {0, 1, 2})  # keep this script off the display's core
fd_sched = os.open(f"/proc/{pid}/task/{tid}/schedstat", os.O_RDONLY)
fd_stat = os.open(f"/proc/{pid}/task/{tid}/stat", os.O_RDONLY)
# A fixed rate has one sleep per frame, so it is sampled twice as often to catch each of them.
step = 0.002 if fixed_hz is None else 0.001
WINDOW = round(0.05 / (step + 0.0001))  # samples per window of about 50 ms


def sample():
    """Time, timeslices so far, CPU wait, CPU time, and whether the thread sleeps right now.

    The CPU time only moves at scheduler ticks while the thread runs, but it is exact while the
    thread sleeps."""
    stat = os.pread(fd_stat, 512, 0)
    run, wait, slices = os.pread(fd_sched, 128, 0).split()
    return time.monotonic_ns(), int(slices), int(wait), int(run), stat[stat.rindex(b")") + 2:][:1] == b"S"


fast = [sample()]
slow = [(0, time.time(), counters())]
end = time.monotonic() + seconds
while time.monotonic() < end:
    time.sleep(step)
    fast.append(sample())
    if (len(fast) - 1) % WINDOW == 0:
        slow.append((len(fast) - 1, time.time(), counters()))
elapsed_ms = (fast[-1][0] - fast[0][0]) / 1e6
print(f"measured {elapsed_ms / 1000:.0f} s; waited for the CPU while runnable: {(fast[-1][2] - fast[0][2]) / 1e6:.1f} ms in total")

# lost[i]: milliseconds of darkness beyond the plan, booked on the sample interval that ends at i.
lost = [0.0] * len(fast)
late_at = []  # fixed rate only: the samples at which a frame start came late

if fixed_hz is None:
    # Rows drawn are counted by the thread's timeslices. Frame times: the moments at which the
    # count passes each multiple of NAPS_PER_FRAME.
    marks, target = [], fast[0][1] + NAPS_PER_FRAME
    for a, b in zip(fast, fast[1:]):
        while b[1] >= target and b[1] > a[1]:
            marks.append(a[0] + (b[0] - a[0]) * (target - a[1]) / (b[1] - a[1]))
            target += NAPS_PER_FRAME
    frames = sorted((b - a) / 1e6 for a, b in zip(marks, marks[1:]))
    if len(frames) < 100:
        sys.exit("too few frames; is a picture on the panel, and does the display run without a fixed rate?")
    pick = lambda q: frames[min(len(frames) - 1, int(q * len(frames)))]
    period = pick(0.5)
    print(f"no fixed rate: {len(frames)} frames; undisturbed frame {period:.2f} ms = {1000 / period:.1f} Hz")
    print(f"frame time: 90 % under {pick(0.9):.2f} ms, 99 % under {pick(0.99):.2f}, 99.9 % under {pick(0.999):.2f}, longest {frames[-1]:.2f}")
    for hz in (95, 90, 85, 80, 75, 70):
        late = sum(1 for f in frames if f > 1000 / hz)
        print(f"  frames longer than a {hz} Hz period ({1000 / hz:.2f} ms): {late} = {100 * late / len(frames):.2f} %")
    for i in range(1, len(fast)):
        dt = (fast[i][0] - fast[i - 1][0]) / 1e6
        lost[i] = dt - (fast[i][1] - fast[i - 1][1]) * period / NAPS_PER_FRAME
else:
    # The thread sleeps once per frame, for what is left of the period, so each wake-up starts a
    # frame. A frame that overruns its period ends without a sleep: the next wake-up comes late
    # by the overrun, and that is the time the panel is darker than planned.
    plan = 1000.0 / fixed_hz
    step_ms = step * 1000
    stalls = [(b[0] - a[0]) / 1e6 for a, b in zip(fast, fast[1:]) if b[0] - a[0] > 2.5 * step * 1e9]
    # CPU time at each sleep (exact there), keyed by the timeslice count during that sleep.
    cpu_at = {}
    for _, slices, _, run, asleep in fast:
        if asleep:
            cpu_at.setdefault(slices, run)
    work, keys = [], sorted(cpu_at)
    for a, b in zip(keys, keys[1:]):
        n, cpu = b - a, (cpu_at[b] - cpu_at[a]) / 1e6
        if cpu <= n * plan + 0.3:  # otherwise a frame without a sleep is inside
            work += [cpu / n] * n
    work.sort()
    if len(work) < 100:
        sys.exit("too few frames; is a picture on the panel, and is the fixed rate right?")
    pick = lambda q: work[min(len(work) - 1, int(q * len(work)))]
    # Wake-ups whose time is known to one sample step (not those seen after a pause of this script).
    wakes = [(fast[i][0], i, fast[i][1]) for i in range(1, len(fast))
             if fast[i][1] > fast[i - 1][1] and fast[i][0] - fast[i - 1][0] <= 2.5 * step * 1e9]
    # The period as it really is (the driver adds a few microseconds per frame): from quiet seconds.
    per_second, j0 = [], 0
    for j in range(1, len(wakes)):
        if wakes[j][0] - wakes[j0][0] >= 1e9:
            per_second.append((wakes[j][0] - wakes[j0][0]) / 1e6 / (wakes[j][2] - wakes[j0][2]))
            j0 = j
    period = sorted(per_second)[len(per_second) // 2] if per_second else plan
    overran, late_wakes, frames_done, before = 0, 0, 0, 0.0
    for (t0, _, c0), (t1, i1, c1) in zip(wakes, wakes[1:]):
        n = c1 - c0
        excess = (t1 - t0) / 1e6 - n * period
        late = 0
        if excess >= 0.5 * period:
            # Frames without a sleep in between? The time says how many fit; the CPU time used
            # says whether there were any, or whether the thread just woke up late.
            late = int(excess / period + 0.25)
            if c0 - 1 in cpu_at and c1 - 1 in cpu_at:
                cpu = (cpu_at[c1 - 1] - cpu_at[c0 - 1]) / 1e6
                late = max(0, min(late, int((cpu - n * pick(0.5)) / period + 0.35)))
            if late == 0:
                late_wakes += 1
        overran += late
        frames_done += n + late
        # Booked as the change of a running total, so that the error of reading a wake-up's time
        # (up to one sample step) does not add up.
        total = (t1 - wakes[0][0]) / 1e6 - frames_done * period
        lost[i1] = total - before
        before = total
        if excess >= 0.5 * period:
            late_at.append(i1)
    print(f"fixed {fixed_hz:g} Hz: measured period {period:.3f} ms = {1000 / period:.2f} Hz; {frames_done} frames, "
          f"{overran} overran the period, {late_wakes} started late after a sleep")
    print(f"work per frame: median {pick(0.5):.2f} ms ({100 * pick(0.5) / period:.0f} % of the period), "
          f"90 % under {pick(0.9):.2f}, 99 % under {pick(0.99):.2f}, 99.9 % under {pick(0.999):.2f}, longest on-time frame {work[-1]:.2f}")
    for share in (0.7, 0.8, 0.9):
        n = sum(1 for w in work if w > share * period)
        print(f"  frames that used more than {100 * share:.0f} % of the period: {n} = {100 * n / len(work):.2f} %")
    print(f"pauses of this script (over {2.5 * step_ms:.1f} ms between samples): {len(stalls)}, longest {max(stalls, default=0):.1f} ms")

total_lost = sum(lost)
print(f"time lost to slow frames: {total_lost:.0f} ms = {100 * total_lost / elapsed_ms:.2f} % (this much darker on average)")

# Brightness per window relative to the plan, and the dips.
windows = []
for (i0, _, d0), (i1, w1, d1) in zip(slow, slow[1:]):
    dt = (fast[i1][0] - fast[i0][0]) / 1e6
    windows.append((w1, dt, 1 - sum(lost[i0 + 1:i1 + 1]) / dt, {k: d1[k] - d0.get(k, 0) for k in d1}))
dips, cur = [], None
for w in windows:
    if w[2] < 0.95:
        if cur and w[0] - cur[-1][0] < 0.12:
            cur.append(w)
        else:
            cur = [w]
            dips.append(cur)
print(f"dips (a 50 ms stretch under 95 % of the planned brightness): {len(dips)} in {elapsed_ms / 1000:.0f} s")
if dips:
    print("  time          length  darkest  new tasks  wifi kB  sd sectors  irq3 mmc1/uart  softirq3 tasklet")
for dip in dips[:60]:
    g = lambda k: sum(w[3].get(k, 0) for w in dip)
    t = dip[0][0] - dip[0][1] / 1000
    print(f"  {time.strftime('%H:%M:%S', time.localtime(t))}.{int(t % 1 * 10)}  {sum(w[1] for w in dip):5.0f} ms  {100 * min(w[2] for w in dip):5.0f} %  "
          f"{g('new tasks'):9d}  {g('wifi kB'):7d}  {g('sd sectors'):10d}  {g('irq3.mmc1'):6d}/{g('irq3.uart-pl011'):<6d}  {g('softirq3.TASKLET'):6d}")
if len(dips) > 60:
    print(f"  ... and {len(dips) - 60} more")

# Fixed rate: every late frame start, also those too small to count as a dip, by size and by what
# else the system did within about 50 ms either side.
if late_at:
    groups = []
    for i in late_at:
        if groups and (fast[i][0] - fast[groups[-1][-1]][0]) < 150e6:
            groups[-1].append(i)
        else:
            groups.append([i])
    wall = lambda i: slow[0][1] + (fast[i][0] - fast[0][0]) / 1e9
    sizes, causes, rows = {}, {}, []
    for g in groups:
        ms = sum(lost[i] for i in g)
        near = windows[max(0, (g[0] - 1) // WINDOW - 1):(g[-1] - 1) // WINDOW + 2]
        seen = lambda k: sum(w[3].get(k, 0) for w in near)
        what = [name for name, hit in (("process start", seen("new tasks") >= 1), ("Wi-Fi", seen("wifi kB") >= 20),
                                       ("SD card", seen("sd sectors") > 0)) if hit] or ["nothing seen"]
        size = "under 1 ms" if ms < 1 else "1-2 ms" if ms < 2 else "2-5 ms" if ms < 5 else "5-10 ms" if ms < 10 else "over 10 ms"
        sizes[size] = sizes.get(size, 0) + 1
        for name in what:
            n, total = causes.get(name, (0, 0.0))
            causes[name] = (n + 1, total + ms)
        rows.append((ms, wall(g[0]), len(g), " + ".join(what)))
    print(f"late frame starts, those within 150 ms taken together: {len(groups)} events")
    print("  by time lost: " + ", ".join(f"{k}: {sizes[k]}" for k in ("under 1 ms", "1-2 ms", "2-5 ms", "5-10 ms", "over 10 ms") if k in sizes))
    print("  by what else happened: " + "; ".join(f"{k}: {n} events, {t:.0f} ms" for k, (n, t) in sorted(causes.items(), key=lambda c: -c[1][1])))
    print("  the largest (time, lost, late starts, what else):")
    for ms, t, n, what in sorted(rows, reverse=True)[:20]:
        print(f"    {time.strftime('%H:%M:%S', time.localtime(t))}.{int(t % 1 * 10)}  {ms:5.1f} ms  {n:2d}  {what}")
