// Filled in by vite.config.ts. Everything is kept on the device at the first visit.
const VERSION = '__VERSION__'
const FILES = __FILES__
// Two GitHub Pages projects can share one origin. Never evict a sibling game.
const SCOPE = self.registration.scope
const PREFIX = `project-infinity:${SCOPE}:`
const NAME = PREFIX + VERSION

self.addEventListener('install', (e) => {
  // Vite hashes the files in assets/. A second cold download of the engine is
  // particularly expensive on mobile data. Revalidate files with stable names.
  e.waitUntil(caches.open(NAME).then((c) => c.addAll(FILES.map((f) => new Request(f, {
    cache: f.startsWith('./assets/') ? 'default' : 'no-cache',
  })))))
})
self.addEventListener('activate', (e) => {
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
// A new version waits until a page that is just starting asks for it.
self.addEventListener('message', (e) => { if (e.data === 'activate') self.skipWaiting() })
self.addEventListener('fetch', (e) => {
  const u = new URL(e.request.url)
  if (e.request.method !== 'GET' || !u.href.startsWith(SCOPE)) return
  e.respondWith((async () => {
    const path = u.pathname.endsWith('/') ? `${u.pathname}index.html` : u.pathname
    return (await (await caches.open(NAME)).match(u.origin + path)) ?? fetch(e.request)
  })())
})
