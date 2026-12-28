export interface Candidate {
  key: string
  size: number
  /** 0 is the safest. */
  rank: number
}

/** Takes from the safest group on, in the given order, until the target is reached. */
export function pick(candidates: Candidate[], target: number): Set<string> {
  const picked = new Set<string>()
  let sum = 0
  for (const c of candidates.toSorted((a, b) => a.rank - b.rank)) {
    if (sum >= target) break
    picked.add(c.key)
    sum += c.size
  }
  return picked
}
