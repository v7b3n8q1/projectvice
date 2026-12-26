// VODKA's page is gone (HTTP 451): its replacement shaders are not asked for at every start any more, and the component says so
import fs from 'fs'
const rd=f=>{const s=fs.readFileSync(f,'utf8');return[s.replace(/\r\n/g,'\n'),s.includes('\r\n')]},wr=(f,s,c)=>fs.writeFileSync(f,c?s.replace(/\n/g,'\r\n'):s)
const ed=(f,ps)=>{let[s,c]=rd(f);for(const [a,b] of ps){if(s.split(a).length!==2)throw Error(f+' x'+(s.split(a).length-1)+': '+a.slice(0,90));s=s.replace(a,()=>b)}wr(f,s,c)}
const OLD='Latest fixed shaders pulled automatically from OG VODKA releases on GitHub (skuza-oss/vodka) on launch.'
const NEW="VODKA's corrected shaders. Their download page is closed. If you have the shader-replace folder, copy it beside ProjectVice.exe; the game also runs without it."
const T={pl:'Poprawione shadery VODKI. Strona, z której się je pobierało, jest zamknięta. Jeśli masz folder shader-replace, skopiuj go obok ProjectVice.exe. Gra działa też bez niego.',
de:'Korrigierte Shader von VODKA. Ihre Download-Seite ist geschlossen. Falls du den Ordner shader-replace hast, kopiere ihn neben ProjectVice.exe. Das Spiel läuft auch ohne ihn.',
es:'Shaders corregidos de VODKA. Su página de descarga está cerrada. Si tienes la carpeta shader-replace, cópiala junto a ProjectVice.exe; el juego también funciona sin ella.',
fr:'Shaders corrigés de VODKA. Leur page de téléchargement est fermée. Si vous avez le dossier shader-replace, copiez-le à côté de ProjectVice.exe ; le jeu fonctionne aussi sans lui.',
it:'Shader corretti di VODKA. La pagina di download è chiusa. Se hai la cartella shader-replace, copiala accanto a ProjectVice.exe; il gioco funziona anche senza.',
ja:'VODKAの修正版シェーダーです。配布ページは閉鎖されています。shader-replaceフォルダーをお持ちの場合はProjectVice.exeの隣にコピーしてください。なくてもゲームは動作します。',
ko:'VODKA의 수정된 셰이더입니다. 다운로드 페이지는 닫혔습니다. shader-replace 폴더가 있다면 ProjectVice.exe 옆에 복사하세요. 없어도 게임은 실행됩니다.',
'pt-BR':'Shaders corrigidos do VODKA. A página de download foi fechada. Se você tem a pasta shader-replace, copie-a para junto do ProjectVice.exe; o jogo também funciona sem ela.',
ru:'Исправленные шейдеры VODKA. Страница загрузки закрыта. Если у вас есть папка shader-replace, скопируйте её рядом с ProjectVice.exe. Игра работает и без неё.',
tr:"VODKA'nın düzeltilmiş gölgelendiricileri. İndirme sayfası kapalı. shader-replace klasörünüz varsa ProjectVice.exe'nin yanına kopyalayın; oyun onsuz da çalışır.",
ar:'مظللات VODKA المصححة. صفحة تنزيلها مغلقة. إذا كان لديك المجلد shader-replace فانسخه بجوار ProjectVice.exe؛ وتعمل اللعبة بدونه أيضًا.',
'zh-CN':'VODKA 的修正着色器。其下载页面已关闭。如果你有 shader-replace 文件夹，请将其复制到 ProjectVice.exe 旁边；没有它游戏也能运行。',
'zh-TW':'VODKA 的修正著色器。其下載頁面已關閉。如果你有 shader-replace 資料夾，請將它複製到 ProjectVice.exe 旁邊；沒有它遊戲也能執行。'}
for(const[l,v]of Object.entries(T)){const f='launcher/src/locales/'+l+'.ts';let[s,c]=rd(f);const L=s.split('\n');const i=L.findIndex(x=>x.startsWith('  '+JSON.stringify(OLD)+':'));if(i<0)throw Error(l);L[i]=`  ${JSON.stringify(NEW)}: ${JSON.stringify(v)},`;wr(f,L.join('\n'),c)}
ed('launcher/src-tauri/src/runtimes.rs',[['detail: "'+OLD+'"','detail: "'+NEW+'"']])
ed('launcher/src/runtime-auto.ts',[[`  return packages.filter(pkg => !(pkg.id === 'fsr' && config.linux?.fsr))`,`  // The replacement shaders' page is closed: asking for them at every start only shows an error.
  return packages.filter(pkg => pkg.id !== 'shaders' && !(pkg.id === 'fsr' && config.linux?.fsr))`]])
ed('launcher/src/pages/settings/graphics-top.ts',[['`${formatBytes(hw.vramBytes)} VRAM`','`${Math.round(hw.vramBytes / 2 ** 30)} GB VRAM`'],['`${formatBytes(hw.ramBytes)} RAM`','`${Math.round(hw.ramBytes / 2 ** 30)} GB RAM`'],['el, formatBytes, formatChoiceLabel','el, formatChoiceLabel']])
