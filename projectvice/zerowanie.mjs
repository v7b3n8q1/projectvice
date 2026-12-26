// Zeroed discards and the tiled alias pool on AMD (LARP_ALIAS_TILED=1). Needs crates/larp-gpu/src/discardzero.rs. Run once from the source root.
import { readFileSync, writeFileSync } from 'node:fs'
const ed = (f, ...rs) => { let s = readFileSync(f, 'utf8'); const nl = s.includes('\r\n'); s = s.replaceAll('\r\n', '\n'); for (const [a, b] of rs) { const n = s.split(a).length - 1; if (n !== 1) throw new Error(`${f}: ${n}x ${a.slice(0, 80)}`); s = s.replace(a, () => b) } writeFileSync(f, nl ? s.replaceAll('\n', '\r\n') : s) }
const G = 'crates/larp-gpu/src/'
ed(G + 'barriers.rs',
[`/// Every subresource of a texture, as a barrier's range.
pub(crate) const WHOLE`, `impl Texture {
    /// Whether the entry discards what the texture held (\`crate::discardzero\`).
    pub(crate) fn discards(&self) -> bool {
        self.flags & BARRIER_FLAG_DISCARD != 0
    }

    /// Leads the entry to the layout of a clear, as a target or by unordered access, and gives
    /// the barrier from there to where it led.
    pub(crate) fn by_way_of(&mut self, target: bool) -> Texture {
        let (access, layout) =
            if target { (ACCESS_RENDER_TARGET, LAYOUT_RENDER_TARGET) } else { (ACCESS_UNORDERED_ACCESS, LAYOUT_UNORDERED_ACCESS) };
        let onward = Texture {
            sync: [SYNC_ALL, self.sync[1]],
            access: [access, self.access[1]],
            layout: [layout, self.layout[1]],
            flags: 0,
            ..*self
        };
        (self.sync[1], self.access[1], self.layout[1]) = (SYNC_ALL, access, layout);
        onward
    }
}

/// Every subresource of a texture, as a barrier's range.
pub(crate) const WHOLE`],
[`const ACCESS_DEPTH_STENCIL_WRITE: u32 = 0x20;`, `const ACCESS_RENDER_TARGET: u32 = 0x8;
const ACCESS_DEPTH_STENCIL_WRITE: u32 = 0x20;`],
[`            crate::passes::by(stats::SITE_TITLE);
            if read.twins.is_empty() {`, `            crate::passes::by(stats::SITE_TITLE);
            let (zeroes, onward) = crate::discardzero::split(list, &mut read.textures, &read.says, &read.copies);
            if read.twins.is_empty() && zeroes.is_empty() {`],
[`            record(&list.list7, &read.kept, &read.textures);
            #[cfg(feature = "diagnostics")]
            recorded(list, stats::SITE_TITLE);
        }
        if invalidates_twin {`, `            record(&list.list7, &read.kept, &read.textures);
            if !zeroes.is_empty() {
                crate::discardzero::record(list, &zeroes, &read.copies);
                record(&list.list7, &[], &onward);
            }
            #[cfg(feature = "diagnostics")]
            recorded(list, stats::SITE_TITLE);
        }
        if invalidates_twin {`])
ed(G + 'host.rs', [`    /// Before a draw or dispatch sets anything on the list: whether the
    /// list holds the state of the pass`, `    /// The layer left the list with state of its own (\`crate::discardzero\`'s descriptor heap): the
    /// title's is set again before its next draw or dispatch ([\`HostList::pass_state_left\`]).
    pub(crate) fn leave_pass_state(&self) {
        self.pass_state.store(true, Ordering::Relaxed);
    }

    /// Whether it is a list of the compute type.
    pub(crate) fn on_compute(&self) -> bool {
        self.compute
    }

    /// Before a draw or dispatch sets anything on the list: whether the
    /// list holds the state of the pass`])
ed(G + 'lib.rs', [`mod vmcalls;`, `mod vmcalls;
mod discardzero;`])
ed(G + 'cardzones.rs', [`    crate::framewaits::report(frames);`, `    crate::discardzero::report(frames);
    crate::framewaits::report(frames);`])
ed(G + 'poolheap.rs', [`    let (offsets, placed) = if tiled {`, `    if tiled && host.is_amd() {
        crate::discardzero::wanted_by_pool();
    }
    let (offsets, placed) = if tiled {`])
ed(G + 'pipeline/manifest.rs', [`    "LARP_CLARITY",`, `    "LARP_CLARITY",
    "LARP_DISCARD_ZERO",`])
