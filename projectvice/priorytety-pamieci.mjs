// Card memory priorities off by default on RDNA 2 (LARP_RESIDENCY_PRIORITY): see residency_priority.rs, enabled()
import fs from 'fs'
const f='crates/larp-gpu/src/residency_priority.rs';let s=fs.readFileSync(f,'utf8');const crlf=s.includes('\r\n');if(crlf)s=s.replace(/\r\n/g,'\n')
const r=(a,b)=>{if(s.split(a).length!==2)throw Error('x'+(s.split(a).length-1)+': '+a.slice(0,80));s=s.replace(a,()=>b)}
r(`//! On by default; \`LARP_RESIDENCY_PRIORITY=0\` (or off/false/no) turns it off.
`,`//! On by default but on RDNA 2 cards ([\`on_for\`]); \`LARP_RESIDENCY_PRIORITY=0\`
//! (or off/false/no) turns it off everywhere, any other value on everywhere.
`)
r(`/// Whether the priorities are set (\`LARP_RESIDENCY_PRIORITY\`, on unless 0).
fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = flag_on(std::env::var("LARP_RESIDENCY_PRIORITY").ok().as_deref());
`,`/// Whether the priorities are set, by what \`LARP_RESIDENCY_PRIORITY\` says and
/// the card. Unset, they are left to the system on RDNA 2: on an RX 6600 (8 GB)
/// in the city, over its budget, the streamed textures left at \`NORMAL\` under
/// everything else went to the PC's memory, and the shading of ray hits, which
/// reads them all over, took 5 to 15 ms a frame in place of 0.3 to 0.6 (nine
/// starts of nine with the priorities and frame generation, none of four
/// without the priorities). Raising or lowering single kinds was worse yet.
fn on_for(asked: Option<&str>, rdna2: bool) -> bool {
    match asked.map(str::trim) {
        None | Some("") => !rdna2,
        asked => flag_on(asked),
    }
}

/// [\`on_for\`] this run.
fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var("LARP_RESIDENCY_PRIORITY").ok();
        let on = on_for(asked.as_deref(), larp_shader::emit::host_is_rdna2());
`)
r(`    use super::{Priority, flag_on, for_texture_flags};`,`    use super::{Priority, flag_on, for_texture_flags, on_for};`)
r(`    #[test]
    fn tiers_in_order_within`,`    #[test]
    fn left_to_the_system_on_rdna2_unless_asked() {
        assert!(on_for(None, false) && on_for(Some(""), false) && on_for(Some("1"), true));
        assert!(!on_for(None, true) && !on_for(Some(" "), true) && !on_for(Some("0"), false));
    }

    #[test]
    fn tiers_in_order_within`)
fs.writeFileSync(f,crlf?s.replace(/\n/g,'\r\n'):s)
