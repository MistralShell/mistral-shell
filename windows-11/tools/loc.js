const fs=require('fs');const s=fs.readFileSync(process.argv[2],'utf8');
const re=/\bE\(((?:\s*"(?:[^"\\]|\\.)*"\s*,?){7})\)/g;let m,out=[];
while(m=re.exec(s)){const a=m[1].match(/"(?:[^"\\]|\\.)*"/g);out.push([JSON.parse(a[0]),a.slice(1)]);}
out.sort((a,b)=>a[0]<b[0]?-1:1);
fs.writeFileSync(process.argv[3],'// Translations: en, pl, de, es, fr, uk\npub static TABLE: &[(&str, [&str; 6])] = &[\n'+out.map(o=>`    ("${o[0]}", [${o[1].join(', ')}]),`).join('\n')+'\n];\n');
console.log(out.length);
for(const o of out) if(/^(s|w|wx|theme|st)\./.test(o[0])) console.log(o[0],o[1][0]);
