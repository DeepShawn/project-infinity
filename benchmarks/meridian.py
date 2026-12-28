"""Independent projection onto image planes. A station is a point on a rational circle."""
from itertools import combinations, product
import numpy as np
q = np.arange(25)-12.
theta = 2*np.arctan(q/13)
b = np.array([np.cos(theta),np.sin(theta),np.zeros(25)]).T
f = np.arange(85)
ray = np.zeros((len(f),3))
ray[:,2]=1024/(f+16)
angles = np.abs(np.sin(theta[:,None]-theta)) + 2*np.eye(len(q))
closest = 156*angles.min()
print('axis separation',angles.min(),'lower bound on unwanted residuals',closest,flush=True)
def verify(a,c):
    # Planets at Z=4 on rays through extra apparent positions in the game.
    slots = [6+6*((a*t+c)%13) for t in range(13)]
    hits = [[slots[0],*slots[1:7]]]+[[slots[0],slots[1+j//4],slots[7+((j//4+j%4)%6)]] for j in range(24)]
    stars=[ray[slots[0]]]
    for place,indices in zip(b,hits):
        for r in indices[1:]:
            t=(4.-place[-1])/(ray[r,2]-place[-1])
            stars.append(place+(ray[r]-place)*t)
    stars=np.array(stars)
    # A point must be on the line from this station to the proposed intersection.
    # Use an independent distance in the 3-D world.
    heading=stars[None,:,:]-b[:,None,:]
    heading /= np.linalg.norm(heading,axis=2,keepdims=True)
    observed=[]
    for station, h, expected in zip(b,heading,hits):
        lines=ray[None,:,:]-station
        errors=np.linalg.norm(np.cross(lines,h[:,None,:]),axis=-1)
        target = np.flatnonzero(errors.min(axis=0)<1e-11)
        assert set(target)==set(expected)
        observed.append(set(target))
    for j in range(1,25):
        assert len(observed[0]&observed[j])==2
    for j,k in combinations(range(6),2):
        for early,late in product(range(4),repeat=2):
            assert observed[0]&observed[1+4*j+early]&observed[1+4*k+late]=={slots[0]}
    return slots[0]
values=[verify(a,c) for a in range(1,13) for c in range(13)]
print('assignments',len(values),'depths',len(set(values)),'distinct triples',len(values)*15*16,'camera/distance hypotheses',len(values)*25*85,flush=True)
