"""Draws the layers of the landing page hero into site/src/assets/hero/.

Every layer is a 720x156 SVG, so the page stacks them and animates each one.
Run from anywhere: python3 design/hero/generate.py
"""
import math, random, re
import xml.etree.ElementTree as ET
from pathlib import Path

DESIGN = Path(__file__).resolve().parent.parent
SPRITES = DESIGN / 'sprites'
OUT = DESIGN.parent / 'site' / 'src' / 'assets' / 'hero'
W,H=720,156
# The scene is drawn around x=180; OX centers it and leaves sky and hills on the
# sides, which wide screens show and narrow ones crop.
OX=180
random.seed(7)
L={}
cur=['bg']
def put(x,y,c):
    x+=OX
    if 0<=x<W and 0<=y<H: L.setdefault(cur[0],{})[(x,y)]=c
def layer(n): cur[0]=n
B=[[0,8,2,10],[12,4,14,6],[3,11,1,9],[15,7,13,5]]
def dith(x,y,v): return v>(B[y%4][x%4]+.5)/16
# clouds: value noise, dithered
def noise(x,y,s):
    def h(i,j): return random.Random(i*7919+j*104729).random()
    i,j=int(x//s),int(y//s); fx,fy=x/s-i,y/s-j
    fx=fx*fx*(3-2*fx); fy=fy*fy*(3-2*fy)
    return (h(i,j)*(1-fx)+h(i+1,j)*fx)*(1-fy)+(h(i,j+1)*(1-fx)+h(i+1,j+1)*fx)*fy
cx,cy=180,62
for y in range(H):
    for x in range(-OX,W-OX):
        n=noise(x,y*2.6,34)*.7+noise(x,y*2.6,11)*.3
        fade=max(0,1-y/110)
        v=(n-.47)*2.6*fade
        if v>0 and dith(x,y,v): put(x,y,'#262626' if v<.55 else '#333333')
# stars
for i in range(460):
    x,y=random.randrange(-OX,W-OX),random.randrange(105)
    c=random.choice(['#3a3a3a','#5c5c5c','#8a8a8a','#3a3a3a'])
    layer('stars1' if i%5==0 else 'stars2' if i%5==1 else 'bg')
    put(x,y,{'#3a3a3a':'#6a6a6a','#5c5c5c':'#a1a1a1','#8a8a8a':'#ededed'}[c] if i%5<2 else c)
layer('bg')
# moon
for y in range(8,40):
    for x in range(44,76):
        d=math.hypot(x-60,y-24)
        if d<=13:
            shade=.95-((x-55)**2+(y-19)**2)/520
            crater=any(math.hypot(x-a,y-b)<r for a,b,r in [(64,20,3),(56,29,2.5),(65,31,2),(55,18,1.6)])
            c='#d4d4d4' if dith(x,y,shade) else '#8a8a8a'
            if crater: c='#8a8a8a' if dith(x,y,shade) else '#5c5c5c'
            put(x,y,c)
# sound rings around the lyre
for k,r in enumerate([52,70,90,114,142]):
    layer(f'ring{k}')
    for a in range(0,3600):
        t=a/3600*2*math.pi
        x,y=int(round(cx+r*math.cos(t))),int(round(cy+r*.62*math.sin(t)))
        if y<118 and abs(math.sin(t))<.82 and (x+y)%(2+k//2)==0 and x%2==0:
            put(x,y,['#8a8a8a','#6a6a6a','#4a4a4a','#3a3a3a','#2a2a2a'][k])
layer('bg')
# ground
for x in range(-OX,W-OX):
    top=int(126+min(((x-180)/180)**2,1)*20+noise(x,0,23)*5)
    for y in range(top,H):
        d=(y-top)/(H-top+1)
        c='#0a0a0a'
        if y==top: c='#3a3a3a'
        elif dith(x,y,.55-d*1.5): c='#1c1c1c'
        put(x,y,c)
# rock under the lyre
for y in range(112,134):
    half=30+(y-112)*1.5
    for x in range(int(180-half),int(180+half)):
        e=noise(x,y,6)
        c='#202020' if dith(x,y,.8-(x-150)/80+e-.5) else '#141414'
        if y==112 or (y<115 and e>.6): c='#4a4a4a'
        put(x,y,c)
# lyre: two curved horns, yoke, sound box, three strings
def stroke(pts,w,hi,mid,lo):
    cells={}
    for i in range(len(pts)-1):
        (x0,y0),(x1,y1)=pts[i],pts[i+1]
        n=int(max(abs(x1-x0),abs(y1-y0))*3)+1
        for s in range(n+1):
            x=x0+(x1-x0)*s/n; y=y0+(y1-y0)*s/n
            for dx in range(-w,w+1):
                for dy in range(-w,w+1):
                    if dx*dx+dy*dy<=w*w+1:
                        p=(int(round(x+dx)),int(round(y+dy)))
                        v=(dx+dy)/(2*w+.01)
                        if p not in cells or v<cells[p]: cells[p]=v
    for (x,y),v in cells.items():
        put(x,y,hi if v<-.15 else (mid if v<.3 or dith(x,y,.5) else lo))
def bez(p0,p1,p2,p3,n=60):
    return [tuple((1-t)**3*p0[i]+3*(1-t)**2*t*p1[i]+3*(1-t)*t*t*p2[i]+t**3*p3[i] for i in (0,1)) for t in [s/n for s in range(n+1)]]
for m in (1,-1):
    f=lambda x,y:(180+m*x,y)
    stroke(bez(f(17,98),f(48,86),f(40,54),f(26,40))+bez(f(26,40),f(16,30),f(22,16),f(36,14))[1:],4,'#ffffff','#d4d4d4','#8a8a8a')
# yoke
stroke([(150,38),(210,38)],2,'#ffffff','#d4d4d4','#8a8a8a')
# sound box
for y in range(92,113):
    t=(y-92)/20
    half=int(round(24*math.sqrt(max(0,1-(t*.86)**2))))
    for x in range(180-half,180+half+1):
        v=.9-(x-(180-half))/(2*half+1)*.8-t*.35
        c='#d4d4d4' if dith(x,y,v) else '#8a8a8a'
        if y<94: c='#ffffff'
        if x in (180-half,180+half) or y==112: c='#5c5c5c'
        put(x,y,c)
for x in (168,180,192):
    if x!=180:
        for y in range(41,100): put(x,y,'#9a9a9a')
    for dx in range(-1,3):
        for dy in range(0,3): put(x+dx,99+dy,'#202020')
for name,bend in (('stringA',0),('stringB',1)):
    layer(name)
    for y in range(41,99):
        o=int(round(bend*2*math.sin(math.pi*(y-41)/58)))
        put(180+o,y,'#ff8a3d'); put(181+o,y,'#ffb37a')
        for dx,v in [(-1,.8),(2,.8),(-2,.55),(3,.55),(-3,.3),(4,.3),(-4,.15),(5,.15)]:
            if dith(180+dx+o,y,v): put(180+dx+o,y,'#7a4220')
layer('bg')
# sprites
def sprite(name,ox,oy,s):
    root=ET.parse(SPRITES/(name+'.svg')).getroot()
    for el in root.iter():
        tag=el.tag.split('}')[-1]; fill=el.get('fill')
        rects=[]
        if tag=='rect':
            rects=[(int(el.get('x',0)),int(el.get('y',0)),int(el.get('width')),int(el.get('height')))]
        elif tag=='path':
            for m in re.finditer(r'M\s*(\d+)[ ,](\d+)\s*h\s*(\d+)\s*v\s*(\d+)',el.get('d')):
                rects.append(tuple(map(int,m.groups())))
        for x,y,w,h in rects:
            for i in range(x*s,(x+w)*s):
                for j in range(y*s,(y+h)*s): put(ox+i,oy+j,fill)
layer('filoA'); sprite('filo-singing',96,92,2)
layer('filoB'); sprite('filo',96,92,2)
def emit(name,g,w,h):
    runs={}
    for y in range(h):
        x=0
        while x<w:
            c=g.get((x,y))
            if not c: x+=1; continue
            n=1
            while g.get((x+n,y))==c: n+=1
            runs.setdefault(c,[]).append(f'M{x} {y}h{n}v1h-{n}z'); x+=n
    (OUT/(name+'.svg')).write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w*4}" height="{h*4}" shape-rendering="crispEdges">'+''.join(f'<path fill="{c}" d="{"".join(d)}"/>' for c,d in runs.items())+'</svg>')
OUT.mkdir(parents=True,exist_ok=True)
for n,g in L.items(): emit(n,g,W,H)
note={(i,j):'#ededed' for j,row in enumerate(['..##','..#.#','..#..','..#..','###..','###..']) for i,ch in enumerate(row) if ch=='#'}
emit('note',note,5,6)
