// Values are filled by vite.config.ts for the exact collection in dist.
const VERSION = '__VERSION__'
const FILES = __FILES__
const CHECKS = __CHECKS__
const BUILD = __RELEASE__
// Two GitHub Pages projects can share one origin. Never evict a sibling game.
const SCOPE = self.registration.scope
const PREFIX = `project-infinity:${SCOPE}:`
const NAME = PREFIX + VERSION
const url = f => new URL(f, SCOPE).href
function request(f, repair = false) {
  return new Request(url(f), {
    cache: !repair && f.startsWith('./assets/') ? 'default' : 'no-cache',
    integrity: CHECKS[FILES.indexOf(f)],
  })
}
async function missing(c) {
  const present = new Set((await c.keys()).map(r => r.url))
  return FILES.filter(f => !present.has(url(f)))
}

// addAll commits the set in one operation. Mismatched HTML during a rolling
// deployment cannot replace the working copy with a partial installation.
self.addEventListener('install', e => {
  e.waitUntil(caches.open(NAME).then(c => c.addAll(FILES.map(f => request(f)))))
})
self.addEventListener('activate', e => {
  e.waitUntil((async () => {
    for (const k of await caches.keys()) {
      if (k.startsWith(PREFIX) && k !== NAME) await caches.delete(k)
      if (/^project-infinity-[a-f0-9]{12}$/.test(k)) {
        const legacy = await caches.open(k)
        if (await legacy.match(SCOPE + 'index.html')) await caches.delete(k)
      }
    }
    await self.clients.claim()
  })())
})

async function handle(e) {
  const client = e.source
  if (!client?.url?.startsWith(SCOPE)) return
  const tell = details => e.ports[0]?.postMessage({ build: BUILD, version: VERSION, total: FILES.length, ...details })
  try {
    const c = await caches.open(NAME)
    let absent = await missing(c)
    if (e.data === 'repair' && absent.length) {
      await c.addAll(absent.map(f => request(f, true)))
      absent = await missing(c)
    }
    const ready = FILES.length - absent.length
    if (e.data === 'activate' && !absent.length) {
      // Never remove the assets from underneath another live game.
      const tabs = await self.clients.matchAll({ type: 'window', includeUncontrolled: true })
      const busy = tabs.some(t => t.id !== client.id && t.url.startsWith(SCOPE))
      if (!busy) await self.skipWaiting()
      tell({ ready, busy })
    } else tell({ ready })
  } catch { tell({ failed: true }) }
}

self.addEventListener('message', e => {
  if (['report','repair','activate'].includes(e.data)) e.waitUntil(handle(e))
})
self.addEventListener('fetch', e => {
  const u = new URL(e.request.url)
  if (e.request.method !== 'GET' || !u.href.startsWith(SCOPE)) return
  e.respondWith((async () => {
    const path = u.pathname.endsWith('/') ? `${u.pathname}index.html` : u.pathname
    const cached = await caches.open(NAME).then(c => c.match(u.origin + path)).catch(() => undefined)
    return cached ?? fetch(e.request)
  })())
})
