/**
 * Keeps a projection in step with backend state: load a snapshot, apply events
 * in revision order, reload when one was missed.
 */
export function createRevisioned<Snapshot extends { rev: number }, Change extends { rev: number }>(options: {
  load: () => Promise<Snapshot>
  reset: (snapshot: Snapshot) => void
  apply: (change: Change) => void
  onError: (e: unknown) => void
}) {
  let rev: number | null = null
  let loading = false
  let again = false
  let waiting: Change[] = []

  async function reload(): Promise<void> {
    if (loading) {
      again = true
      return
    }
    loading = true
    try {
      do {
        again = false
        const snapshot = await options.load()
        rev = snapshot.rev
        options.reset(snapshot)
        const queued = waiting
        waiting = []
        for (const change of queued) apply(change)
      } while (again)
    } catch (e) {
      options.onError(e)
    } finally {
      loading = false
    }
  }

  function apply(change: Change): void {
    if (rev === null || change.rev <= rev) return
    if (change.rev === rev + 1) {
      rev = change.rev
      options.apply(change)
    } else {
      void reload()
    }
  }

  return {
    reload,
    push(change: Change): void {
      if (loading) waiting.push(change)
      else apply(change)
    },
  }
}
