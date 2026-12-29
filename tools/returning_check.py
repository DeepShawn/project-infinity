"""Replay actual X11 taps and compare them to the independent quartic."""
import math
from pathlib import Path
import sys

if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from benchmarks.returning import expected

ENTRY = [("home", "home", "rooms"), ("atlas", "atlas", "returning")]
TOUR = [
    ("start", "task:5"), ("chord", "level:1"), ("third", "delay:0"),
    ("fixed", "path:2"), ("last", "next"), ("old", "next"), ("impact", "next"),
    ("entry", "next"), ("arrival", "mark"), ("one", "path:1"),
    ("same", "mark"), ("two", "path:0"), ("first", "mark"), ("won", "level:1"),
    ("changed", "recall"), ("recalled", "task:6"), ("field", "path:1"),
    ("offset", "next"), ("return", "next"), ("meeting", "next"), ("early", "guide"),
    ("guide", "close"), ("back", "next"), ("closed", "back"),
]
ROUTE = [(name,"returning","rift-"+button) for name,button in TOUR]


def require(condition, message):
    if not condition:
        raise ValueError("Time gate: " + message)


def inspect_rift(v):
    k, ticks = v["setting"]
    require(type(k) is int and -42 <= k <= 42 and type(ticks) is int and 32 <= ticks <= 80, "setting")
    paths = list(expected(k / 8, ticks / 4))
    rank = v["rank"]
    require(type(rank) is int and 0 <= rank < len(paths), "path")

    def close(a, b):
        return math.isclose(a, b, rel_tol=0, abs_tol=1e-8)

    for p, angle, stop in zip(paths, v["angles"], v["arrivals"], strict=True):
        require(close(angle, p[6]) and close(stop, p[5]), "landing")
    _, slope, exit_time, collision, entry, stop, _, x, z, vx, vz, *_ = paths[rank]
    for a, b in zip(v["times"], [exit_time, collision, entry, stop], strict=True):
        require(close(a, b), "event")
    now = v["t"]
    require(close(v["duration"], max(entry, stop)) and 0 <= now <= v["horizon"], "clock")
    require(close(v["horizon"], max(max(p[4], p[5]) for p in paths)), "last event")
    scatter = [p[5] for p in paths if p[3]]
    gap = abs(scatter[0] - scatter[1]) if len(scatter) == 2 else -1
    require(close(v["gap"], gap), "separation")
    young = now <= (entry or stop) + 1e-9
    old = bool(entry and exit_time - 1e-9 <= now <= stop + 1e-9)
    require(v["alive"] == [young, old], "two ages")

    # Reconstruct BOTH positions from the tangent impulse, including the
    # one still travelling when its other age has already reached the rim.
    tangent = complex(slope**2, slope * math.sqrt(1 - slope**2))
    a = now - 15
    b = complex(x, z) + complex(vx, vz) * (now - (collision or exit_time))
    if collision:
        if now > collision:
            a = collision - 15 + tangent * (now - collision)
        else:
            b = complex(x, z) + tangent * (collision - now)
    for (px, pz), target in zip(v["points"], (a if young else 0, b if old else 0), strict=True):
        require(close(px, target.real) and close(pz, target.imag), "position")
    if collision and close(collision, now):
        require(close(math.dist(*v["points"]), 1.5), "contact")


def states_match(states):
    require(set(states) == {name for name,_ in TOUR}, "states")
    for v in states.values():
        inspect_rift(v)
    require(states["start"]["seals"] == 0 and states["chord"]["setting"] == [18,49], "new")
    require(states["third"]["setting"] == [19,49] and states["fixed"]["setting"] == [19,48], "adjust")
    require(0.04 < states["fixed"]["gap"] < 0.041, "near coincidence")
    for i,key in enumerate(("old","impact","entry","arrival")):
        q = states[key]
        require(q["rank"] == 2 and q["t"] == q["times"][i] > 0, key)
    require([states[k]["seen"] for k in ("one","two","won","changed","recalled")] == [4,6,7,0,7], "mask")
    require([states[k]["t"] for k in ("one","same","two","first")] == [states["arrival"]["t"]]*4, "one clock")
    require(states["won"]["seals"] == 1 and states["won"]["done"] and states["won"]["record"] == [19,48], "seal")
    require(states["changed"]["setting"] == [20,48] and states["recalled"]["setting"] == [19,48], "recall")
    require(states["field"]["task"] == 6 and states["field"]["setting"] == [27,70], "lab")
    for i,key in enumerate(("return","meeting","closed","early")):
        v = states[key]
        require(v["rank"] == 1 and v["t"] == v["times"][i] > 0, key)
    early = states["early"]
    require(3.3 < early["times"][2]-early["t"] < 3.31 and early["alive"] == [True,True], "early signal")
    require(states["guide"] == dict(early,guide=True) and states["back"] == early, "manual")
    require(states["closed"]["alive"] == [True,False], "gone")
    print("Time gate", early["angles"], early["times"], states["won"]["gap"])


case = MeasuredRoute(ENTRY, ROUTE, states_match, "returning.json", "INFINITY_RETURNING_TEST", 89)
complete = case.complete
observe = case.observe

if __name__ == "__main__":
    observe(*sys.argv[1:])
