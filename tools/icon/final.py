import importlib.util, sys

src=open(__file__.replace('final.py','make2.py')).read()
src=src[:src.index('out=[]')]  # helpers only
exec(src)
from PIL import Image, ImageDraw
# Brighter tile than the other drafts so the black outlines stand out: graphite, stronger glow.
BG=(46,46,52,255)
def wanted(im):
    im=glow(im,RED,(-150,450,900,1600),a=185,blur=160); im=glow(im,BLUE,(1150,450,2200,1600),a=185,blur=160); return im
im=wanted(base()); d=ImageDraw.Draw(im)
d.text((S/2+20,S/2-110),'H',font=F(1150),fill=WHITE,anchor='mm',stroke_width=44,stroke_fill=(0,0,0,255))
n=6; R=92; gap=218; x0=S/2-gap*(n-1)/2
for i in range(n):
    # GTA-style wanted star: a black outline around a white star; the unlit one is dark inside
    star(d,x0+i*gap,1590,R+26,(0,0,0,255),r_ratio=0.47)
    star(d,x0+i*gap,1590,R,WHITE if i<5 else (52,52,58,255))
im=clip(im)
im.save('launcher/src-tauri/icons/icon.ico',sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
big=im.resize((1024,1024),Image.LANCZOS); big.save('launcher/src-tauri/icons/icon-1024.png')
im.resize((512,512),Image.LANCZOS).save('/mnt/user-data/outputs/hotwire-icon-final.png')
# small-size check
row=Image.new('RGB',(16+24+32+48+64+128+256+8*10,280),(40,40,44)); x=10
for s in (16,24,32,48,64,128,256):
    row.paste(im.resize((s,s),Image.LANCZOS),(x,270-s),im.resize((s,s),Image.LANCZOS)); x+=s+10
row.save('/mnt/user-data/outputs/hotwire-icon-sizes.png')
