// VODKA 0.8.1's replacement shaders go into the release, with their sources (shaders/vodka-0.8.1) and credit
import fs from 'fs'
const rd=f=>{const s=fs.readFileSync(f,'utf8');return[s.replace(/\r\n/g,'\n'),s.includes('\r\n')]},wr=(f,s,c)=>fs.writeFileSync(f,c?s.replace(/\n/g,'\r\n'):s)
const ed=(f,ps)=>{let[s,c]=rd(f);for(const [a,b] of ps){if(s.split(a).length!==2)throw Error(f+' x'+(s.split(a).length-1)+': '+a.slice(0,90));s=s.replace(a,()=>b)}wr(f,s,c)}
const OLD="VODKA's corrected shaders. Their download page is closed. If you have the shader-replace folder, copy it beside ProjectVice.exe; the game also runs without it."
const NEW="VODKA 0.8.1's corrected shaders, included with ProjectVice. VODKA's own page is gone, so there are no newer ones to download."
const T={pl:'Poprawione shadery z VODKI 0.8.1, dołączone do ProjectVice. Strona VODKI już nie istnieje, więc nowszych nie da się pobrać.',
de:'Korrigierte Shader aus VODKA 0.8.1, in ProjectVice enthalten. Die Seite von VODKA gibt es nicht mehr, daher sind keine neueren verfügbar.',
es:'Shaders corregidos de VODKA 0.8.1, incluidos con ProjectVice. La página de VODKA ya no existe, así que no hay versiones más nuevas para descargar.',
fr:"Shaders corrigés de VODKA 0.8.1, fournis avec ProjectVice. La page de VODKA n'existe plus : il n'y en a pas de plus récents à télécharger.",
it:'Shader corretti di VODKA 0.8.1, inclusi in ProjectVice. La pagina di VODKA non esiste più, quindi non ce ne sono di più recenti da scaricare.',
ja:'VODKA 0.8.1の修正版シェーダーです。ProjectViceに含まれています。VODKAのページはなくなったため、新しいものはダウンロードできません。',
ko:'VODKA 0.8.1의 수정된 셰이더로, ProjectVice에 포함되어 있습니다. VODKA 페이지가 없어져 더 새로운 버전은 받을 수 없습니다.',
'pt-BR':'Shaders corrigidos do VODKA 0.8.1, incluídos no ProjectVice. A página do VODKA não existe mais, então não há versões mais novas para baixar.',
ru:'Исправленные шейдеры из VODKA 0.8.1, входят в ProjectVice. Страницы VODKA больше нет, поэтому более новых скачать нельзя.',
tr:"VODKA 0.8.1'in düzeltilmiş gölgelendiricileri, ProjectVice ile birlikte gelir. VODKA'nın sayfası artık yok, bu yüzden daha yenisi indirilemez.",
ar:'مظللات VODKA 0.8.1 المصححة، مضمّنة مع ProjectVice. لم تعد صفحة VODKA موجودة، لذا لا توجد إصدارات أحدث للتنزيل.',
'zh-CN':'VODKA 0.8.1 的修正着色器，已包含在 ProjectVice 中。VODKA 的页面已不存在，因此没有更新的版本可下载。',
'zh-TW':'VODKA 0.8.1 的修正著色器，已包含在 ProjectVice 中。VODKA 的頁面已不存在，因此沒有更新的版本可下載。'}
for(const[l,v]of Object.entries(T)){const f='launcher/src/locales/'+l+'.ts';let[s,c]=rd(f);const L=s.split('\n');const i=L.findIndex(x=>x.startsWith('  '+JSON.stringify(OLD)+':'));if(i<0)throw Error(l);L[i]=`  ${JSON.stringify(NEW)}: ${JSON.stringify(v)},`;wr(f,L.join('\n'),c)}
ed('launcher/src-tauri/src/runtimes.rs',[['detail: "'+OLD+'"','detail: "'+NEW+'"']])
ed('launcher/src/runtime-auto.ts',[["// The replacement shaders' page is closed: asking for them at every start only shows an error.","// The replacement shaders come with the release and their page is gone: asking for them only shows an error."]])
ed('projectvice/AUTHORS.txt',[
["their work: running the title, translating its shaders, ray tracing, input, sound and saves.\n","their work: running the title, translating its shaders, ray tracing, input, sound and saves.\n\nThe corrected shaders in the shader-replace folder are VODKA 0.8.1's, unchanged. They were made by skuza and VODKA's\ncontributors from translations of the game's own shaders (GPL-3.0). Their source code is in shaders\\vodka-0.8.1 of the\nsource package.\n"],
['VODKA       https://github.com/skuza-oss/vodka\n','VODKA       https://github.com/skuza-oss/vodka (no longer available)\n']])
ed('projectvice/wydanie/README.txt',[
["NOT INCLUDED\nThe shader-replace folder (VODKA's replacement shaders, derived from the game's). The launcher tries to download it, but its source\nmay be gone. The game runs without it; reflections and some lights may look worse. If you have it, copy it beside ProjectVice.exe.\n","SHADERS\nThe shader-replace folder holds VODKA 0.8.1's corrected shaders for shadows, reflections and lights. Keep it beside ProjectVice.exe.\nVODKA's page is gone, so the launcher cannot download it again; if it is damaged, install ProjectVice once more.\n"],
["CZEGO TU NIE MA\nFolderu shader-replace (poprawione shadery VODKI, zrobione na podstawie shaderów gry). Launcher próbuje go pobrać, ale źródło może już nie istnieć.\nBez niego gra działa, ale odbicia i część świateł mogą wyglądać gorzej. Jeśli masz ten folder, skopiuj go obok ProjectVice.exe.\n","SHADERY\nW folderze shader-replace są poprawione shadery VODKI 0.8.1: cienie, odbicia i światła. Trzymaj go obok ProjectVice.exe.\nStrona VODKI już nie istnieje, więc launcher nie pobierze ich ponownie. Jeśli coś się uszkodzi, zainstaluj ProjectVice jeszcze raz.\n"]])
ed('projectvice/wydanie/spakuj.ps1',[
["foreach ($t in \"$me\\README.txt\"",`# VODKA 0.8.1's replacement shaders: only the files its manifest lists, each with the listed hash; their sources are in shaders\\vodka-0.8.1
New-Item -ItemType Directory "$out\\shader-replace" | Out-Null; $m = Get-Content "$inst\\shader-pack-manifest.json" -Raw | ConvertFrom-Json; if ($m.tag -ne 'v0.8.1') { throw "shader pack $($m.tag): its sources are not here" }
foreach ($f in $m.files.PSObject.Properties) { $p = "$inst\\shader-replace\\$($f.Name)"; if ((Get-FileHash $p).Hash -ne $f.Value) { throw "shader pack: $($f.Name)" }; if ($f.Name -like '*.dxil' -and -not (Test-Path "$src\\shaders\\vodka-0.8.1\\$($f.Name -replace 'dxil$', 'hlsl')")) { throw "no source: $($f.Name)" }; Copy-Item $p "$out\\shader-replace" }
Copy-Item "$inst\\shader-pack-manifest.json" $out
foreach ($t in "$me\\README.txt"`],
['(data|cache|logs|webview|shader-replace)','(data|cache|logs|webview)']])
ed('projectvice/wydanie/testy.ps1',[['New-Item -ItemType Directory "$d\\data\\X"','New-Item -ItemType Directory -Force "$d\\data\\X"']])
