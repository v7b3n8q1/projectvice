// With PV_RELEASE set at build time the programs keep no path of the PC they were built on (it holds the user name).
import { readFileSync, writeFileSync } from 'node:fs'
const root = process.argv[2] + '/'
const put = (f, a, b) => { let t = readFileSync(root + f, 'utf8'); if (t.includes(b)) return; const crlf = t.includes('\r\n'); t = t.replaceAll('\r\n', '\n'); if (t.split(a).length !== 2) throw new Error(f); writeFileSync(root + f, (crlf ? t.replace(a, () => b).replaceAll('\n', '\r\n') : t.replace(a, () => b))) }
put('crates/larp-core/src/policy.rs', '    // crates/larp-core -> workspace root\n    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")\n',
  '    // crates/larp-core -> workspace root; none in a release (PV_RELEASE): the marker check below still holds\n    if option_env!("PV_RELEASE").is_some() {\n        return PathBuf::from(r"\\\\?\\projectvice-source-tree");\n    }\n    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")\n')
put('launcher/src-tauri/src/platform/windows/paths.rs', '    let source_shaders = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders/replace");\n    [root.join("shader-replace"), source_shaders]\n',
  '    let source_shaders = Path::new(option_env!("PV_RELEASE").map_or(env!("CARGO_MANIFEST_DIR"), |_| r"\\\\?\\projectvice-source-tree")).join("../../shaders/replace");\n    [root.join("shader-replace"), source_shaders]\n')
console.log('release paths in')
