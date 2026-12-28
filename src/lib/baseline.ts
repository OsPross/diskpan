/** Scans, newest first. Those minutes apart say little, so prefer one at least half a day older. */
export const defaultBaseline = <T extends { at: number }>(scans: T[]): T =>
  scans.slice(1).find((s) => scans[0].at - s.at >= 12 * 3_600_000) ?? scans[scans.length - 1]
