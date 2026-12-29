"""Independent design audit in inertial coordinates. scipy is optional,
used to reproduce the published experiment, never by the game."""
import sys,math,csv
from math import sin,cos,hypot
from scipy.integrate import solve_ivp
from scipy.optimize import brentq

def equilibrium(x):
    return x-0.8*math.copysign((x+0.2)**-2,x+0.2)-0.2*math.copysign((x-0.8)**-2,x-0.8)
INNER, RIGHT, LEFT = (brentq(equilibrium,a,b,xtol=1e-15) for a,b in [(-.19,.79),(.81,2.),(-2.,-.21)])

def acceleration(t,p):
    x,y,u,v=p
    c,s=cos(t),sin(t)
    ax,ay=x+.2*c,y+.2*s
    bx,by=x-.8*c,y-.8*s
    a=.8/hypot(ax,ay)**3
    b=.2/hypot(bx,by)**3
    return u,v,-(a*ax+b*bx),-(a*ay+b*by)

def local(t,p):
    x,y,u,v=p
    c,s=cos(t),sin(t)
    x,y=c*x+s*y,c*y-s*x
    return x,y,c*u+s*v+y,c*v-s*u-x

def surface(fn,direction,terminal=False):
    def probe(t,p):
        x,y,_,_=local(t,p)
        return fn(x,y)
    probe.terminal=terminal
    probe.direction=direction
    return probe

surfaces = [
    surface(lambda x,y:hypot(x+.2,y)-.09,-1,True),
    surface(lambda x,y:hypot(x-.8,y)-.056,-1,True),
    surface(lambda x,y:hypot(x,y)-1.48,1,True),
    surface(lambda x,y:x-INNER,1),
    surface(lambda x,y:hypot(x-.8,y)-.24,-1),
    surface(lambda x,y:x-RIGHT,1),
    surface(lambda x,y:x-LEFT,-1),
    surface(lambda x,y:x-INNER,-1),
    surface(lambda x,y:hypot(x-.3,y-math.sqrt(.75))-.18,-1),
]
def course(k,a):
    angle=math.radians(a)
    initial=(.24,-.12,k/100*cos(angle)+.12,k/100*sin(angle)+.24)
    sol=solve_ivp(acceleration,(0.,6.),initial,events=surfaces,method='DOP853',
                  atol=2e-13,rtol=2e-12,max_step=.028)
    if not sol.success:raise ValueError((k,a,sol.message))
    def first(i, limit=10., after=0.):
        return next((float(t) for t,p in zip(sol.t_events[i],sol.y_events[i])
                     if t>after and abs(local(t,p)[1]) < limit),0.)
    entry=first(3,.18)
    enda=next((i+1 for i,t in enumerate(sol.t_events[:3]) if len(t)),0)
    return (k,a,enda,sol.t[-1],entry,first(4,after=entry) if entry else 0.,first(5,.3),first(6,.4),
            first(7,.18,entry) if entry else 0.,first(8),*local(sol.t[-1],sol.y[:,-1]))

if __name__=="__main__":
    out=csv.writer(sys.stdout,lineterminator='\n')
    out.writerow(['speed','angle','end','time','gate','fly','exit','left','back','visit','x','y','u','v'])
    for speed in range(60,125,2):
        for angle in range(0,360,5):
            out.writerow([f'{x:.15g}' for x in course(speed,angle)])
        sys.stdout.flush()
        print('completed',speed,file=sys.stderr,flush=True)
