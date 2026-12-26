import { createHash } from 'node:crypto'

/** Create a self-contained worker from immutable response bytes. The cache
 * identity includes both the code doing the checking and each resource. */
export function manifest(template: string, entries: Map<string, Buffer>, build: string): string {
  const hash = createHash('sha256')
  const checks: string[] = []
  const names = [...entries.keys()].sort()
  for (const name of names) {
    const bytes = entries.get(name)!
    const digest = createHash('sha256').update(bytes).digest('base64')
    hash.update(JSON.stringify([name, digest]))
    checks.push('sha256-' + digest)
  }
  const version = hash.update(build).update(template).digest('hex').slice(0, 12)
  return template.replace('__VERSION__', version).replace('__FILES__', JSON.stringify(names))
    .replace('__CHECKS__', JSON.stringify(checks)).replace('__RELEASE__', JSON.stringify(build))
}
