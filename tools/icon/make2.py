from PIL import Image, ImageDraw, ImageFont, ImageFilter
import math
S=2048
RED=(229,56,59,255); BLUE=(45,115,255,255); WHITE=(242,242,243,255); BG=(18,18,20,255); EDGE=(61,61,68,255)
F=lambda sz:ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans-BoldOblique.ttf',sz)
def base():
    im=Image.new('RGBA',(S,S),(0,0,0,0)); d=ImageDraw.Draw(im)
    d.rounded_rectangle([80,80,S-80,S-80],radius=400,fill=BG,outline=EDGE,width=24)
    return im
def glow(im,color,box,a=150,blur=140):
    g=Image.new('RGBA',(S,S),(0,0,0,0)); ImageDraw.Draw(g).ellipse(box,fill=color[:3]+(a,))
    return Image.alpha_composite(im,g.filter(ImageFilter.GaussianBlur(blur)))
def clip(im):
    m=Image.new('L',(S,S),0); ImageDraw.Draw(m).rounded_rectangle([80,80,S-80,S-80],radius=400,fill=255)
    out=Image.new('RGBA',(S,S),(0,0,0,0)); out.paste(im,(0,0),m)
    ImageDraw.Draw(out).rounded_rectangle([80,80,S-80,S-80],radius=400,outline=EDGE,width=24); return out
def star(d,cx,cy,R,fill,r_ratio=0.44,rot=0):
    pts=[(cx+(R if k%2==0 else R*r_ratio)*math.sin(k*math.pi/5+rot),cy-(R if k%2==0 else R*r_ratio)*math.cos(k*math.pi/5+rot)) for k in range(10)]
    d.polygon(pts,fill=fill)
def wanted(im):
    im=glow(im,RED,(-150,500,850,1550),a=120,blur=170); im=glow(im,BLUE,(1200,500,2200,1550),a=120,blur=170); return im
out=[]
# A — star set into the H's crossbar
im=wanted(base()); d=ImageDraw.Draw(im)
d.text((S/2+20,S/2+40),'H',font=F(1250),fill=WHITE,anchor='mm')
star(d,S/2+30,S/2+30,300,BG); star(d,S/2+30,S/2+30,220,RED)
out.append(('A  Star in the H',clip(im)))
# B — H over a row of five wanted stars
im=wanted(base()); d=ImageDraw.Draw(im)
d.text((S/2+20,S/2-110),'H',font=F(1150),fill=WHITE,anchor='mm')
for i in range(5):
    star(d,520+i*252,1590,105,WHITE if i<3 else (90,90,98,255))
out.append(('B  H + wanted meter',clip(im)))
# C — big star behind, H in front
im=wanted(base()); d=ImageDraw.Draw(im)
star(d,1024,1080,820,(40,40,46,255))
d.text((S/2+20,S/2+90),'H',font=F(1080),fill=WHITE,anchor='mm')
out.append(('C  H on a star',clip(im)))
W=3*560; H=620
sheet=Image.new('RGB',(W,H),(40,40,44)); sd=ImageDraw.Draw(sheet)
f=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf',30)
for i,(label,img) in enumerate(out):
    img=img.resize((512,512),Image.LANCZOS); img.save(f'{label[0]}.png')
    x=i*560+24; sheet.paste(img,(x,20),img); sd.text((x+256,575),label,font=f,fill=(230,230,235),anchor='mm')
sheet.save('/mnt/user-data/outputs/hotwire-icon-options-2.png')
