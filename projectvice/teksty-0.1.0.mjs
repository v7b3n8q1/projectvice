// The strings of "Match my PC" in every language of the launcher, RAW's taken out; the shell's import; the layout
import fs from 'fs'
const D='launcher/src/'
const rd=f=>{const s=fs.readFileSync(f,'utf8');return[s.replace(/\r\n/g,'\n'),s.includes('\r\n')]},wr=(f,s,c)=>fs.writeFileSync(f,c?s.replace(/\n/g,'\r\n'):s)
const ed=(f,ps)=>{let[s,c]=rd(f);for(const [a,b] of ps){if(s.split(a).length!==2)throw Error(f+' x'+(s.split(a).length-1)+': '+a.slice(0,90));s=s.replace(a,()=>b)}wr(f,s,c)}
const K=['Match my PC','Match settings','Matched','Settings matched to this PC','Picks the settings that suit your graphics card, memory and processor. You can change them afterwards.']
const T={
 pl:['Dobierz pod mój komputer','Dobierz ustawienia','Dobrane','Ustawienia dobrane do tego komputera','Wybiera ustawienia pasujące do Twojej karty, pamięci i procesora. Potem możesz je zmienić.'],
 de:['An meinen PC anpassen','Einstellungen anpassen','Angepasst','Einstellungen an diesen PC angepasst','Wählt Einstellungen, die zu Grafikkarte, Speicher und Prozessor passen. Du kannst sie danach ändern.'],
 es:['Ajustar a mi PC','Ajustar opciones','Ajustado','Opciones ajustadas a este PC','Elige las opciones adecuadas para tu tarjeta gráfica, memoria y procesador. Después puedes cambiarlas.'],
 fr:['Adapter à mon PC','Adapter les réglages','Adapté','Réglages adaptés à ce PC','Choisit les réglages adaptés à votre carte graphique, votre mémoire et votre processeur. Vous pouvez ensuite les modifier.'],
 it:['Adatta al mio PC','Adatta le impostazioni','Adattato','Impostazioni adattate a questo PC','Sceglie le impostazioni adatte a scheda grafica, memoria e processore. Puoi modificarle in seguito.'],
 ja:['このPCに合わせる','設定を合わせる','調整済み','このPCに合わせた設定です','グラフィックカード、メモリ、プロセッサに合う設定を選びます。後から変更できます。'],
 ko:['내 PC에 맞추기','설정 맞추기','맞춤 완료','이 PC에 맞춘 설정','그래픽 카드, 메모리, 프로세서에 맞는 설정을 고릅니다. 나중에 바꿀 수 있습니다.'],
 'pt-BR':['Ajustar ao meu PC','Ajustar configurações','Ajustado','Configurações ajustadas a este PC','Escolhe as configurações adequadas à sua placa de vídeo, memória e processador. Você pode alterá-las depois.'],
 ru:['Подобрать под мой ПК','Подобрать настройки','Подобрано','Настройки подобраны под этот ПК','Выбирает настройки, подходящие вашей видеокарте, памяти и процессору. Потом их можно изменить.'],
 tr:['Bilgisayarıma göre ayarla','Ayarları eşleştir','Eşleşti','Ayarlar bu bilgisayara göre seçildi','Ekran kartınıza, belleğinize ve işlemcinize uygun ayarları seçer. Sonradan değiştirebilirsiniz.'],
 ar:['ملاءمة جهازي','ملاءمة الإعدادات','تمت الملاءمة','إعدادات ملائمة لهذا الجهاز','يختار الإعدادات المناسبة لبطاقة الرسوميات والذاكرة والمعالج. يمكنك تغييرها لاحقًا.'],
 'zh-CN':['匹配我的电脑','匹配设置','已匹配','设置已匹配这台电脑','选择适合显卡、内存和处理器的设置，之后仍可更改。'],
 'zh-TW':['配合我的電腦','配合設定','已配合','設定已配合這台電腦','選擇適合顯示卡、記憶體和處理器的設定，之後仍可變更。'],
}
const q=s=>JSON.stringify(s)
for(const[l,v]of Object.entries(T)){const f=D+'locales/'+l+'.ts';let[s,c]=rd(f);const lines=s.split('\n');const at=lines.findIndex(x=>x.startsWith('  "RAW":'));const hint=lines.findIndex(x=>x.startsWith('  "The best picture: full textures'));if(at<0||hint<0)throw Error(l)
 const out=lines.filter((_,i)=>i!==at&&i!==hint);out.splice(Math.min(at,hint),0,...K.map((k,i)=>`  ${q(k)}: ${q(v[i])},`));wr(f,out.join('\n'),c)}
ed(D+'shell.ts',[[`import { applyGraphicsPreset, resetExperimental,`,`import { applyGraphicsPreset, applyMatch, resetExperimental,`],[`    case 'match-pc':
      applyMatch()`,`    case 'match-pc':
      clearTrimUndo()
      applyMatch()`]])
ed(D+'pages/settings/graphics-top.ts',[["t('{0} VRAM', formatBytes(hw.vramBytes))","`${formatBytes(hw.vramBytes)} VRAM`"],["t('{0} RAM', formatBytes(hw.ramBytes))","`${formatBytes(hw.ramBytes)} RAM`"],['icons.check : icons.chip','icons.check : icons.settings']])
ed(D+'projectvice.css',[
[`  --rail: 212px;`,`  --rail: 108px;`],
[`  grid-template-rows: 34px auto minmax(0, 1fr) auto;`,`  grid-template-rows: 34px auto auto minmax(0, 1fr);`],
[`.app-frame > .tabs { grid-column: 2; grid-row: 2; }
.app-frame > .canvas { grid-column: 2; grid-row: 3; min-width: 0; }
.app-frame > .actionbar { grid-column: 2; grid-row: 4; }`,`.app-frame > .actionbar { grid-column: 2; grid-row: 2; }
.app-frame > .tabs { grid-column: 2; grid-row: 3; }
.app-frame > .canvas { grid-column: 2; grid-row: 4; min-width: 0; }`],
[`  padding: 26px 12px 16px;
  background: var(--panel);`,`  padding: 20px 10px 14px;
  background: var(--panel);`],
[`.top .brand { flex-direction: column; align-items: flex-start; gap: 12px; margin: 0 0 28px; padding-inline: 10px; }
.top .brand .brand-mark { width: 58px; height: 47px; aspect-ratio: auto; }
.top .brand b, .top.compact-links .brand b { display: block; font: 800 22px/1 Archivo, system-ui; font-stretch: 112%; letter-spacing: -0.01em; }`,`.top .brand { flex-direction: column; align-items: center; gap: 9px; margin: 0 0 22px; padding-inline: 0; }
.top .brand .brand-mark { width: 50px; height: 41px; aspect-ratio: auto; }
.top .brand b, .top.compact-links .brand b { display: block; font: 800 13.5px/1 Archivo, system-ui; font-stretch: 108%; letter-spacing: 0; }`],
[`  gap: 12px;
  height: 42px;
  padding: 0 12px;
  border-radius: 8px;
  font: 600 15px/1 Archivo, var(--font-sans);
  font-stretch: 100%;
  text-transform: none;
}
.top .nv svg { width: 18px; height: 18px; flex: none; opacity: 0.8; }`,`  flex-direction: column;
  justify-content: center;
  gap: 7px;
  height: 66px;
  padding: 0 4px;
  border-radius: 10px;
  font: 600 12.5px/1 Archivo, var(--font-sans);
  font-stretch: 100%;
  text-align: center;
  text-transform: none;
}
.top .nv svg { width: 21px; height: 21px; flex: none; opacity: 0.8; }`],
[`  height: var(--h, 42px);
  transform: translateY(var(--y, 0));
  border-radius: 8px;
  background: linear-gradient(90deg, color-mix(in srgb, var(--accent) 26%, transparent), color-mix(in srgb, var(--accent) 6%, transparent));
  box-shadow: inset 3px 0 0 var(--accent);`,`  height: var(--h, 66px);
  transform: translateY(var(--y, 0));
  border-radius: 10px;
  background: color-mix(in srgb, var(--accent) 15%, transparent);
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 45%, transparent);`],
[`.top .badge { position: static; margin-inline-start: auto; }
.app-frame .pv-by { align-items: flex-start; gap: 3px; padding: 12px 10px 0; border-top: 1px solid var(--border); white-space: normal; }
.pv-by strong { font-size: 13px; }`,`.top .badge { position: absolute; inset: 6px 14px auto auto; margin: 0; }
.app-frame .pv-by { align-items: center; gap: 3px; padding: 12px 0 0; border-top: 1px solid var(--border); white-space: normal; text-align: center; }
.pv-by strong { font-size: 12px; }`],
[`.app-frame .looks { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 8px; padding: 0; }`,`/* ---- the PC and the button that picks for it */
.match { display: flex; align-items: center; gap: 16px; margin-bottom: 14px; padding: 16px 18px; border-radius: 12px; background: linear-gradient(100deg, color-mix(in srgb, var(--accent) 17%, var(--panel)), var(--panel) 62%); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 38%, var(--border)); }
.match.on { background: var(--panel); box-shadow: inset 0 0 0 1px var(--border); }
.match-icon { display: grid; place-items: center; flex: none; width: 44px; height: 44px; border-radius: 12px; background: color-mix(in srgb, var(--accent) 20%, transparent); color: var(--accent); }
.match.on .match-icon { background: color-mix(in srgb, var(--ok) 16%, transparent); color: var(--ok); }
.match-icon svg { width: 22px; height: 22px; }
.match > div { flex: 1; min-width: 0; }
.match h2 { margin: 0 0 3px; font: 800 17px/1.2 Archivo, var(--font-sans); font-stretch: 104%; }
.match p { margin: 0; color: var(--fg-muted); font-size: 14px; line-height: 1.4; }
.match .match-pc { margin-top: 4px; color: var(--fg); font-weight: 600; font-size: 13px; }
.match .btn { flex: none; height: 42px; padding-inline: 20px; border-radius: 9px; }
.app-frame .looks { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 8px; padding: 0; }`],
[`#launch-more svg { transform: rotate(180deg); }
.app-frame h1`,`#launch-more svg { transform: none; }
.app-frame h1`],
[`/* ---- footer */
.app-frame .actionbar { height: 68px; min-height: 68px; background: var(--page); }`,`/* ---- Play and what the launcher is doing, across the top */
.app-frame .actionbar { height: 68px; min-height: 68px; margin-inline: var(--inset); padding-inline: 16px 10px; border: 1px solid var(--border); border-radius: 14px; background: var(--panel); flex-direction: row-reverse; }
.app-frame .actionbar .launch-group { order: 1; margin: 0; }
.app-frame .actionbar .rail-update-btn { height: 40px; padding: 0 12px; align-items: center; background: none; box-shadow: inset 0 0 0 1px var(--border-strong); }
.app-frame #launch-menu { top: 108px; bottom: auto; }
.app-frame #update-menu { top: 108px; bottom: auto; }`],
[`.app-frame .tabs { height: 46px; align-items: center; gap: 10px; border: 0; padding-block: 0 8px; }`,`.app-frame .tabs { height: 58px; align-items: center; gap: 10px; border: 0; padding-block: 12px 6px; }`],
[`  .top .nv, .top.compact-links .nv { justify-content: center; padding: 0; }`,`  .top .nv, .top.compact-links .nv { height: 48px; padding: 0; }
  .match { flex-wrap: wrap; }`],
])
