/** Labels from a comma separated input, without blanks and repetitions. */
export function parseLabels(input: string): string[] {
  const seen = new Map<string, string>()
  for (const raw of input.split(',')) {
    const label = raw.trim()
    if (label && !seen.has(label.toLowerCase())) seen.set(label.toLowerCase(), label)
  }
  return [...seen.values()]
}
