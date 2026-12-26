/** The start screen's picture: the logo before a striped sun, palms and stars. Colours follow the theme. */
type Leaf = [angle: number, length: number, droop: number]

const leaf = ([angle, l, d]: Leaf): string => `<path transform="rotate(${angle})" d="M0 0C${l * 0.35} ${-d * 1.5} ${l * 0.75} ${-d} ${l} ${d * 1.1}C${l * 0.72} ${d * 0.05} ${l * 0.6} ${d * 0.5} ${l * 0.52} ${d * 0.2}C${l * 0.45} ${d * 0.75} ${l * 0.36} ${d * 0.5} ${l * 0.32} ${d * 0.28}C${l * 0.2} ${d * 0.7} ${l * 0.1} ${d * 0.4} 0 0"/>`
const right: Leaf[] = [[-8, 128, 34], [24, 122, 32], [-44, 120, 30], [62, 98, 26]]
const left: Leaf[] = [[-6, 124, 34], [28, 116, 32], [-42, 112, 30], [66, 92, 26]]

const palm = (x: number, y: number, size: number, side = 1): string => `<g class="sc-palm" transform="translate(${x} ${y}) scale(${size * side} ${size})">
  <path d="M-9 0C-4 -90 6 -180 26 -262L36 -258C20 -178 12 -90 13 0Z"/>
  <g transform="translate(30 -262)">${right.map(leaf).join('')}<g transform="scale(-1 1)">${left.map(leaf).join('')}</g><circle cx="-7" cy="8" r="8"/><circle cx="8" cy="10" r="8"/></g></g>`

const bigLogo = `<g transform="translate(676 214) scale(2.45) translate(-38 -56)">
  <path class="sc-v1" d="M38 56H92L127 156L110 206H99Z"/><path class="sc-v2" d="M92 56L127 156L110 206L70 56Z"/><path class="sc-v3" d="M127 156L110 206H99L112 160Z"/>
  <path class="sc-f1" d="M117 206L169 56H226L213 82H181L174 101H204L191 127H165L158 146H182L152 206Z"/><path class="sc-f2" d="M169 56H226L219.5 69H164.5Z"/><path class="sc-f3" d="M117 206L141 137L160 140L158 146H182L152 206Z"/></g>`

const stars = Array.from({ length: 42 }, (_, i) => `<circle cx="${(i * 277) % 1360}" cy="${60 + (i * 193) % 420}" r="${1 + (i % 3) * 0.7}" opacity="${0.18 + (i % 4) * 0.1}"/>`).join('')

/** `id` keeps the gradients of two pictures on one page (the start screen and its preview) apart. */
export function sunset(id = 'sc'): string {
  return `<svg class="sunset" viewBox="0 0 1360 850" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
    <defs>
      <linearGradient id="${id}-sun" x1="0" y1="0" x2="0" y2="1"><stop class="sc-s1" offset="0"/><stop class="sc-s2" offset="1"/></linearGradient>
      <linearGradient id="${id}-fade" x1="0" x2="1"><stop class="sc-bg" offset="0"/><stop class="sc-bg" offset=".34" stop-opacity=".55"/><stop class="sc-bg" offset=".55" stop-opacity="0"/></linearGradient>
      <clipPath id="${id}-disc"><circle cx="905" cy="455" r="365"/></clipPath>
    </defs>
    <g clip-path="url(#${id}-disc)"><rect x="500" y="80" width="860" height="440" fill="url(#${id}-sun)"/>
      <rect class="sc-b1" x="500" y="540" width="860" height="58"/><rect class="sc-b2" x="500" y="622" width="860" height="46"/><rect class="sc-b3" x="500" y="694" width="860" height="34"/><rect class="sc-b4" x="500" y="754" width="860" height="22"/></g>
    <g opacity=".3"><rect class="sc-b1" y="540" width="540" height="58"/><rect class="sc-b2" y="622" width="560" height="46"/><rect class="sc-b3" y="694" width="600" height="34"/></g>
    ${palm(560, 852, 1.12)}${palm(1262, 852, 1.55, -1)}${palm(1120, 852, 0.74)}
    ${bigLogo}
    <rect width="1360" height="850" fill="url(#${id}-fade)"/><g class="sc-stars">${stars}</g>
  </svg>`
}

export const smallLogo = `<svg class="brand-mark" viewBox="38 56 188 150" aria-hidden="true"><path fill="var(--fg)" d="M38 56H92L127 156L110 206H99Z"/><path fill="var(--accent)" d="M117 206L169 56H226L213 82H181L174 101H204L191 127H165L158 146H182L152 206Z"/></svg>`
