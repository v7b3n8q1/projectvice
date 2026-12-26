import { readFileSync, writeFileSync } from 'node:fs'
const f = process.argv[2] + '/launcher/src-tauri/tauri.conf.json'
writeFileSync(f, readFileSync(f, 'utf8').replace('"width": 1040', '"width": 1180').replace('"height": 700', '"height": 740'))
