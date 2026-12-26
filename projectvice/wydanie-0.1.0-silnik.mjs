// ProjectVice 0.1.0, engine: the memory experiments stay off unless asked for (not proven faster), and on an RX 6000 card with
// a small budget only pipelines drawn before are kept from the start (what the release was played with)
import fs from 'fs'
const ed=(f,ps)=>{let s=fs.readFileSync(f,'utf8');const crlf=s.includes('\r\n');if(crlf)s=s.replace(/\r\n/g,'\n');for(const [a,b] of ps){if(s.split(a).length!==2)throw Error(f+' x'+(s.split(a).length-1)+': '+a.slice(0,90));s=s.replace(a,()=>b)}fs.writeFileSync(f,crlf?s.replace(/\n/g,'\r\n'):s)}
const G='crates/larp-gpu/src/'
ed(G+'heaps.rs',[
[`/// Whether the card's buffers lie in small heaps (\`LARP_SMALL_CARD_HEAPS\`, 1 or 0; unset: on a card with a
/// tight budget, \`crate::cardmem::tight_budget\`).
fn small_card_heaps() -> bool {
    static ASKED: std::sync::LazyLock<Option<bool>> =
        std::sync::LazyLock::new(|| match std::env::var("LARP_SMALL_CARD_HEAPS").as_deref().map(str::trim) {
            Ok("1") => Some(true),
            Ok("0") => Some(false),
            _ => None,
        });
    ASKED.unwrap_or_else(crate::cardmem::tight_budget)
}`,`/// Whether the card's buffers lie in small heaps (\`LARP_SMALL_CARD_HEAPS=1\`). Off by default: it gives
/// back some hundred megabytes in a city, and no run was faster for it yet.
fn small_card_heaps() -> bool {
    static ON: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var("LARP_SMALL_CARD_HEAPS").is_ok_and(|v| v.trim() == "1"));
    *ON
}`],
[`/// A heap's size for [\`Kind::Card\`] on a card with a tight budget ([\`small_card_heaps\`]).`,`/// A heap's size for [\`Kind::Card\`] with [\`small_card_heaps\`].`]])
ed(G+'rt.rs',[
[`/// \`LARP_RT_SHRINK\`: 1 or 0; unset, on a card with a tight budget that is not NVIDIA's (not tried there).
fn shrinks() -> bool {
    static ASKED: OnceLock<Option<bool>> = OnceLock::new();
    ASKED
        .get_or_init(|| match std::env::var("LARP_RT_SHRINK").as_deref().map(str::trim) {
            Ok("1") => Some(true),
            Ok("0") => Some(false),
            _ => None,
        })
        .unwrap_or_else(|| crate::cardmem::tight_budget() && !larp_shader::emit::host_nvidia())
}`,`/// \`LARP_RT_SHRINK=1\`. Off by default: in a city it took the structures from 2.0 to 0.8 GB over a run, and
/// no run was faster for it yet.
fn shrinks() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_RT_SHRINK").is_ok_and(|v| v.trim() == "1"))
}`]])
ed(G+'pipeline/make.rs',[
[`fn parse_preload_no_depth_mode(val: Option<&str>, on_wine: bool) -> PreloadNoDepthMode {
    let default = if on_wine {`,`fn parse_preload_no_depth_mode(val: Option<&str>, only_drawn: bool) -> PreloadNoDepthMode {
    let default = if only_drawn {`],
[`        let mode = parse_preload_no_depth_mode(env.as_deref(), crate::host::on_wine());`,`        // An RX 6000 card with a small budget keeps the few it drew before: every pipeline kept takes memory
        // of the card's, and a city needs all of it.
        let only_drawn = crate::host::on_wine() || (larp_shader::emit::host_is_rdna2() && crate::cardmem::small_card());
        let mode = parse_preload_no_depth_mode(env.as_deref(), only_drawn);`]])
