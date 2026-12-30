import fs from 'node:fs'
const {launch}=await import(process.argv[2]+'/test/e2e/browser.mjs')
const t0=Date.now()
const {page,errors,close}=await launch()
console.log('started',Date.now()-t0,'ms')
for(const f of process.argv.slice(4)){
  const b64=fs.readFileSync(f).toString('base64'); const t=Date.now()
  const out=await page.evaluate(async([b64,name])=>{
    const data=Uint8Array.from(atob(b64),c=>c.charCodeAt(0)).buffer; const n=window.nekoAnimation
    const say=async(c,a={})=>{try{const r=await n.call(c,a);return r}catch(e){return {error:String(e)}}}
    const open=await say('open',{files:[{name,data}],discard:true}); const o={open:(open.error||open.result?.animations||open),status:(await say('status')).result}
    o.checks={};o.status={bones:o.status.bones,animations:o.status.animations}
    for(const a of o.status?.animations??[]){const nm=a.name??a; const s=await say('animation',{action:'open',name:nm}); const c=await say('check'); o.checks[nm]=c.result??c.error; if(s.error)o.checks[nm+' select']=s.error}
    return o
  },[b64,f.split('/').at(-1)]).catch(e=>String(e))
  console.log(f.split('/').at(-1),Date.now()-t,'ms',JSON.stringify(out,null,1).slice(0,9000))
}
const pic=await page.evaluate(async()=>{const r=await window.nekoAnimation.call('picture',{from:['left','front'],size:300});if(!r.picture)return 'ERR '+JSON.stringify(r).slice(0,400);let s='';for(const c of r.picture)s+=String.fromCharCode(c);return btoa(s);r.picture?btoa(String.fromCharCode(...r.picture)):JSON.stringify(r).slice(0,500)}).catch(e=>String(e))
fs.writeFileSync(process.argv[3]+'/pic.b64',pic)
console.log('errors',errors.slice(0,5)); await close()
