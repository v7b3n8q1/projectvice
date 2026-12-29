const startKey = 'projectvice.updateAtStart'

// Whether the launcher asks GitHub for a newer version when it starts.
export function checksAtStart(): boolean {
  try { return localStorage.getItem(startKey) !== 'off' } catch { return true }
}

export function setChecksAtStart(on: boolean): void {
  try { localStorage.setItem(startKey, on ? 'on' : 'off') } catch { /* session only */ }
}
