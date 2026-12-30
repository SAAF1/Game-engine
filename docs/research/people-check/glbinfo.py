import json,struct,sys
b=open(sys.argv[1],'rb').read()
n=struct.unpack('<I',b[12:16])[0]
j=json.loads(b[20:20+n])
print({k:(len(v) if isinstance(v,(list,dict)) else v) for k,v in j.items()})
print(j.get('extensionsRequired'),j.get('extensionsUsed'))
for a in j.get('animations',[]):
    s=[j['accessors'][x['input']] for x in a['samplers']]
    print(a.get('name'),len(a['channels']),'dur',max(x['max'][0] for x in s),'keys',max(x['count'] for x in s), {x.get('interpolation') for x in a['samplers']}, a.get('extras'))
if len(sys.argv)>2:
    for k in j['skins'][:1]:
        for i in k['joints']: x=j['nodes'][i]; print(i,x.get('name'),[round(v,3) for v in x.get('translation',[0,0,0])],x.get('rotation') and [round(v,3) for v in x['rotation']])
