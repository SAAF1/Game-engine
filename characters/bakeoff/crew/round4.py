import re
exec(open('/home/user/paint/crew.py').read().split("men={")[0])
st=lambda new:(lambda s:re.sub(r"strands = \{.*?\}","strands = { "+new+" }",s))
r=B
r=sec(r,"hair",lambda s:st("per_card = 3, radius = 0.0085, loose = 0.06, spread = 1.25, steps = 3, under = 1.3")(s).rstrip()+'\natlas = "/home/user/atlas/tools/hair-atlas/head_shade.png"\n\n' if 'atlas' not in s else s)
r=sec(r,"beard",lambda s:re.sub(r"length = \{.*?\}","length = { cheek = 0.28, lip = 0.36, chin = 0.42, neck = 0.24 }",st("count = 9500, radius = 0.0045, loose = 0.025, steps = 2, tone = 0.3")(s)))
r=sec(r,"beard",lambda s:re.sub(r"messy = .*","messy = 0.45",re.sub(r"fade = .*","fade = 1.0",s)))
r=sec(r,"brows",lambda s:re.sub(r"thick = .*","thick = 0.42",re.sub(r"length = .*","length = 0.95",re.sub(r"colors = .*","colors = [[30, 23, 19], [88, 68, 54]]",st("count = 640, radius = 0.0036, loose = 0.09, steps = 3, tone = 0.5, vary = 0.5")(s)))))
r=sec(r,"lashes",lambda s:st("count = 0, per_card = 1, radius = 0.0042, loose = 0.05, steps = 3, vary = 0.4")(s).replace("count = 0, ",""))
r=sec(r,"skin",lambda s:re.sub(r"beard_shade = .*","beard_shade = 0.12",s))
r=sec(r,"eyes",lambda s:re.sub(r"white = .*","white = [176, 166, 160]",re.sub(r"box = .*","box = [0.052, 0.052, 0.450, 0.450]",re.sub(r'photo = .*','photo = "/home/user/g/G09-irises_1.jpg"',s))))
r=sec(r,'skin',lambda s:s if 'oil' in s else s.replace('[skin]','[skin]\noil = 0.6'))
r=r.replace('root = 0.7 ','root = 0.95 ').replace('tip = 1.1','tip = 1.05')
open('/home/user/paint/public_man.toml','w').write(r)
