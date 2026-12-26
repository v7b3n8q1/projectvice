import { readFileSync, writeFileSync } from 'node:fs'
const ed = (f, ...rs) => { let s = readFileSync(f, 'utf8'); const nl = s.includes('\r\n'); s = s.replaceAll('\r\n', '\n'); for (const [a, b] of rs) { const n = s.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n}x ${a.slice(0, 80)}`); s = s.replace(a, () => b) } writeFileSync(f, nl ? s.replaceAll('\n', '\r\n') : s) }
const G = 'crates/larp-gpu/src/'
ed(G + 'poolheap.rs',
[`    // (Measured on Windows NVIDIA only: AMD and Wine keep the placed layout
    // until they are tried, CONTRIBUTING.md Rule 2.)`,
`    // (Measured on Windows, NVIDIA and an RX 6600: other AMD cards and Wine keep
    // the placed layout until they are tried, CONTRIBUTING.md Rule 2.)`],
[`(!host.is_amd() || tiled_asked())`, `(!host.is_amd() || tiled_on_amd())`],
[`/// Whether \`LARP_ALIAS_TILED=1\` asks for the tiled layout on an AMD card too.
fn tiled_asked() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_ALIAS_TILED").is_ok_and(|v| v.trim() == "1"))
}`, `/// Whether an AMD card has the tiled layout: an RX 6000 one, and with \`LARP_ALIAS_TILED=1\` any.
/// On an RX 6600 the pool took 528 MB so, for 1525 MB placed. What the title discards is zeroed
/// then ([\`crate::discardzero\`]) and its first tracing frames are not held back (\`rt::held\`):
/// members lie over each other, so what a dropped pass leaves unwritten is another's content.
pub(crate) fn tiled_on_amd() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var("LARP_ALIAS_TILED").is_ok_and(|v| v.trim() == "1");
        alias_tiled() && (asked || larp_shader::emit::host_is_rdna2()) && !crate::host::on_wine()
    })
}`])
ed(G + 'rt.rs',
[`/// \`LARP_RT_HOLD_FRAMES\` frames (60 on an AMD host, else 0) from the first one that traces,`,
`/// \`LARP_RT_HOLD_FRAMES\` frames (60 on an AMD host whose alias pool is not in tiles, else 0:
/// in tiles the outputs left unwritten show as blown-out light) from the first one that traces,`],
[`asked.unwrap_or(if larp_shader::emit::host_is_amd() { 60 } else { 0 })`,
`asked.unwrap_or(if larp_shader::emit::host_is_amd() && !crate::poolheap::tiled_on_amd() { 60 } else { 0 })`])
