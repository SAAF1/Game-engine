"""One sheet of everything the trial laid, failures included."""
import json, numpy as np, ways, ways_v1, draw, check
W, Hh = 560, 340; ims = []
def lay(n, w=ways): return w.build(json.load(open(f'recipes/{n}.json')), 'recipes')[0]
def add(P, text, yaw, pitch, **k): ims.append(draw.label(draw.shot(P, W, Hh, yaw, pitch, **k), text, 14))
mx = lambda q: q['H'][..., 0].mean(); mz = lambda q: q['H'][..., 2].mean(); my = lambda q: q['H'][..., 1].mean()
P = lay('boat'); add(P, 'Rowing boat, 61 pieces', 35, 28); add(P, 'same, near-side planks left off', 50, 18, show=lambda q: not (q['part'] == 'planks' and mx(q) < 0))
P = lay('steel_hull'); add(P, 'Steel tug hull, 136 pieces', 35, 20); add(P, 'same, deck and near-side plates left off', 50, 28, show=lambda q: q['part'] != 'deck plates' and not (q['part'] == 'plates' and mx(q) < 0))
P = lay('plane'); add(P, 'Plane body, 229 pieces', 40, 15); add(P, 'same, half the skin left off', 40, 15, show=lambda q: not (q['part'] == 'skin' and mz(q) < 6.1))
P = lay('house'); add(P, 'Two-storey house, 944 pieces', 30, 22); add(P, 'same, boards left off', 30, 22, show=lambda q: 'boards' not in q['part'])
add(lay('brick'), 'Bonded brick corner, 881', 30, 18); add(lay('chimney'), 'Round stone tower, 420', 30, 25); add(lay('arch'), 'Stone arch, 43', 25, 12); add(lay('barrel'), 'Barrel, 30', 30, 30)
add(lay('bridge'), 'Truss bridge, 129', 35, 18); add(lay('crane'), 'Tower crane, 3 recipes nested', 35, 8); add(lay('concrete'), 'Concrete frame, poured cells, 84', 30, 25); add(lay('chair'), 'Chair, 16', 30, 20)
add(lay('cannon'), 'Cannon on its carriage, 10', 40, 22)
P, c, bad, off = check.run('moulded_ship', True); red = {i for k in bad for i in k}
add(P, 'Shape read from a finished model, %d pieces' % len(P), 215, 15); add(P, 'same, near side off: RED = pieces that cross', 60, 20, show=lambda q: not (q['part'] in ('planks', 'ribs', 'port frames') and mx(q) < 0) and q['part'] not in ('deck planks', 'beams'), red=red)
P = lay('big_ship'); add(P, '57 m three-decker, rough lines, %d pieces' % len(P), 40, 14)

for q in P: q['H'] = q['H'][(q['H'][..., 2].mean(1) > 0) & (q['H'][..., 2].mean(1) < 9)]
P = [q for q in P if len(q['H'])]; add(P, 'same, a 9 m slice amidships', 25, 10)
P = lay('steel_hull', ways_v1); add(P, 'FAILED FIRST RUN: wide plates laid flat', 215, -15)
P = lay('plane', ways_v1); add(P, 'FAILED FIRST RUN: skin across the curve', 25, 12)
P = lay('house'); 
for q in P: q['H'] = np.array([h for h in q['H'] if h[:, 1].max() > 6.9 and h[:, 0].min() < 2.5]).reshape(-1, 8, 3)
P = [q for q in P if len(q['H'])]; add(P, 'STILL WRONG: open notch along the ridge', 80, 8, box=[[0, 6.9, 2.3], [.6, 7.7, 3.7]])
draw.sheet(ims, 4).save('picture.png')
