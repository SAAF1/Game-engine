# name seed variety tone red freckles iris inner age weight muscle blink
men=[
("man01",101,.95,[196,150,126],1.3,.5,[88,108,120],[120,120,96],.75,.5,.6,.35,"about 50, fair, wind-burned nose and cheeks, freckles, deep crow's feet"),
("man02",207,.95,[74,48,36],.5,.0,[46,30,20],[60,40,26],.45,.45,.75,.25,"about 28, very dark brown skin, smooth, small old scar through the left eyebrow area"),
("man03",313,.95,[168,124,92],.8,.1,[60,42,28],[84,60,36],.95,.6,.4,.45,"about 65, light olive, deep lines and age spots, heavy lids"),
("man04",419,.95,[204,160,138],1.2,.8,[70,100,84],[120,110,70],.3,.35,.5,.2,"about 19, pale, many freckles, a few blemishes, sunburned ears"),
("man05",523,.95,[118,78,56],.7,.05,[50,34,22],[70,48,30],.6,.7,.6,.3,"about 38, brown skin, pockmarked cheeks, darker under the eyes"),
("man06",631,.95,[182,136,108],1.4,.2,[96,112,124],[110,110,100],.85,.8,.5,.4,"about 58, ruddy, broken veins on nose and cheeks, weathered neck"),
("man07",733,.95,[96,64,46],.5,.0,[44,30,20],[58,40,26],.8,.4,.65,.35,"about 55, dark brown skin, fine wrinkles, a long healed scar on the right cheek"),
("man08",839,.95,[176,130,96],.7,.0,[52,36,24],[72,50,32],.5,.5,.6,.3,"about 32, tan, even skin, chapped lips, squint lines"),
("man09",941,.95,[190,146,118],1.0,.3,[90,80,50],[120,100,56],.65,.55,.7,.3,"about 44, tanned light skin, pale forehead where the hat sat, broken-looking nose"),
]
if __name__=="__main__":
    for n,s,v,t,r,f,i,inn,a,w,m,b,_ in men:
        open(f"/home/user/men/{n}.toml","w").write(f'''name = "{n}"
private = false
[head]
seed = {s}
variety = {v}
expression = {{ eyeBlink_L = {(b-.2)*.7:.2f}, eyeBlink_R = {(b-.2)*.7:.2f}, eyeSquint_L = {b:.2f}, eyeSquint_R = {b:.2f} }}
[skin]
size = 1024
tone = {t}
red = {r*.6:.2f}
freckles = {f}
beard_shade = 0
scalp_shade = 0
[eyes]
iris = {i}
inner = {inn}
ring = [30, 24, 20]
white = [170, 158, 148]
[body]
muscle = {m}
weight = {w}
age = {a}
height = 0.5
''')
