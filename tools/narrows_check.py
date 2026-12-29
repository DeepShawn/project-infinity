"""A measured pair of launches in a clean X11 window. No scripted events."""
from pathlib import Path
from math import cos, sin, hypot, isclose, radians, sqrt
import csv
import sys
if __package__:
    from .route_check import MeasuredRoute
else:
    from route_check import MeasuredRoute

ENTRY = [("home", "home", "braid"), ("choice", "braid", "narrows")]
TOUR = [
    ("start","trip:2"), ("wrong","pin"), ("pinned","angle:0"), ("launch","event"),
    ("gate","event"), ("near","event"), ("closed","axes"), ("inertial","zero"),
    ("rewound","angle:1"), ("changed","recall"), ("recalled","trip:4"),
    ("lagoon","speed:1"), ("more","angle:1"), ("outer","event"), ("station","event"),
    ("complete","help"), ("guide","close"), ("again","back"),
]
ROUTE = [(name,"narrows","burn-"+action) for name,action in TOUR]
TIMES = ("gate", "fly", "exit", "left", "back", "visit")
END = ["Time", "Sun", "Moon", "Rim"]


def require(ok, why):
    if not ok:
        raise ValueError("Narrows: " + why)


def independent():
    with (Path(__file__).resolve().parents[1]/"benchmarks"/"jacobi.csv").open() as source:
        return {(int(row["speed"]),int(row["angle"])):row for row in csv.DictReader(source)}


def inspect_course(q, reference):
    r = reference[(q["speed"], q["angle"])]
    require(q["end"] == END[int(r["end"])] and 0 <= q["t"] <= q["duration"] <= 6, "end")
    require(abs(q["duration"] - float(r["time"])) < 1e-8, "contact")
    for value,name in zip(q["times"],TIMES,strict=True):
        wanted = float(r[name])
        require((value == 0) == (wanted == 0) and abs(value-wanted) < 1e-8, "crossing "+name)
    t = q["t"]
    x,y,u,v = q["rotating"]
    c,s = cos(t),sin(t)
    for a,b in zip(q["inertial"], (c*x-s*y, c*y+s*x,c*(u-y)-s*(v+x),s*(u-y)+c*(v+x)), strict=True):
        require(isclose(a,b,rel_tol=0.,abs_tol=1e-10),"inertial change of axes")
    level=x*x+y*y+1.6/hypot(x+.2,y)+.4/hypot(x-.8,y)-u*u-v*v
    require(abs(level-q["level"]) < 1e-8 and 0 <= q["drift"] < 1e-8, "conservation")
    require(not q["running"], "exact steps at rest")
    # Independently computed roots of dΩ/dx on y = 0.
    inner, right, left = .438075958538366, 1.2710486907398812, -1.0828394642022436
    critical = [k*k+1.6/abs(k+.2)+.4/abs(k-.8) for k in (inner, right, left)]
    initial = .24**2+.12**2+1.6/hypot(.44,.12)+.4/hypot(.56,.12)-(q["speed"]/100)**2
    require(abs(q["level"]-initial) < 1e-12, "initial energy")
    require(q["gates"] == [initial < k for k in critical], "critical levels")
    if t == 0:
        a = radians(q["angle"])
        speed = q["speed"]/100
        start = (.24,-.12,speed*cos(a),speed*sin(a))
        require(max(abs(v-w) for v,w in zip(q["rotating"],start,strict=True)) < 1e-12,"heading")
    elif t == q["duration"]:
        for name,value in zip(("x","y","u","v"),q["rotating"],strict=True):
            require(abs(value-float(r[name])) < (2e-8 if name in ("x","y") else 6e-8), "endpoint "+name)
    elif t in q["times"]:
        crossed = (
            abs(x-inner) < 1e-9 and abs(y)<.18 and u>0,
            abs(hypot(x-.8,y)-.24) < 1e-9 and (x-.8)*u+y*v<0,
            abs(x-right) < 1e-9 and abs(y)<.30 and u>0,
            abs(x-left) < 1e-9 and abs(y)<.40 and u<0,
            abs(x-inner) < 1e-9 and abs(y)<.18 and u<0,
            abs(hypot(x-.3,y-sqrt(.75))-.18) < 1e-9 and (x-.3)*u+(y-sqrt(.75))*v<0,
        )
        require(crossed[q["times"].index(t)], "direction or boundary")


def states_match(states):
    ref = independent()
    require(set(states) == {name for name,_ in TOUR}, "steps")
    for q in states.values():
        inspect_course(q,ref)
    wrong, launch = states["wrong"], states["launch"]
    require(states["start"]["gates"] == [False]*3 and states["start"]["stamps"] == 0, "locked")
    require(wrong["end"]=="Moon" and wrong["angle"]==10 and wrong["target"]==-1,"collision")
    require(launch["speed"]==86 and launch["angle"]==5 and launch["end"]=="Sun", "direction")
    require(abs(launch["level"]-wrong["level"]) < 1e-13 and states["pinned"]["pinned"]==[86,10], "level")
    require(launch["gates"]==[True, True, False] and launch["parallel"], "two courses")
    for key,i in [("gate",0), ("near",1), ("closed",4), ("station",5), ("complete",3)]:
        state=states[key]
        require(state["t"]==state["times"][i]>0 and state["solved"]==(i in (3,4)), "event "+key)
    done=states["closed"]
    require(done["best"]==[86,5] and done["stamps"]==1 and done["rotating"][2]<0, "return")
    require(states["inertial"]==dict(done,frame=True), "same physics")
    require(states["changed"]["angle"] == 10 and not states["changed"]["parallel"], "return to source")
    require(states["recalled"]==states["rewound"] and states["recalled"]["t"]==0,"recall")
    long=states["complete"]
    require(long["mission"]==4 and long["stamps"]==2 and long["best"]==[120,95],"second delivery")
    require(states["guide"]==dict(long,guide=True) and states["again"]==long,"manual")
    print("Narrow gates", done["t"], long["t"], "levels", done["level"], long["level"])


case=MeasuredRoute(ENTRY, ROUTE, states_match, "narrows.json", "INFINITY_NARROWS_TEST", 80)
complete=case.complete
observe=case.observe
if __name__ == "__main__":
    observe(*sys.argv[1:])
