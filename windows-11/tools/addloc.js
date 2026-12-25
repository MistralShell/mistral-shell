// node tools/addloc.js file.json  — {key:[en,pl,de,es,fr,uk]}; adds or replaces, keeps the table sorted by bytes
const fs=require('fs');const F=__dirname+'/../src/loc_table.rs';const L=fs.readFileSync(F,'utf8').split('\n');const h=L.slice(0,2),m=new Map();
for(const l of L){const q=/^    \("([^"]+)", /.exec(l);if(q)m.set(q[1],l)}
const n=JSON.parse(fs.readFileSync(process.argv[2],'utf8'));for(const k in n){if(n[k].length!==6)throw k;m.set(k,`    ("${k}", [${n[k].map(s=>JSON.stringify(s)).join(', ')}]),`)}
const k=[...m.keys()].sort((a,b)=>Buffer.compare(Buffer.from(a),Buffer.from(b)));fs.writeFileSync(F,h.join('\n')+'\n'+k.map(x=>m.get(x)).join('\n')+'\n];\n');console.log(k.length);
