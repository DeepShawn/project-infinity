// Filled in by vite.config.ts. Everything is kept on the device at the first visit.
const VERSION = '__VERSION__'
const FILES = __FILES__
const NAME = `project-infinity-${VERSION}`

self.addEventListener('install', (e) => {
  e.waitUntil(caches.open(NAME).then((c) => c.addAll(FILES.map((f) => new Request(f, { cache: 'reload' })))))
})
self.addEventListener('activate', (e) => {
  e.waitUntil((async () => {
    for (const k of await caches.keys()) if (k.startsWith('project-infinity-') && k !== NAME) await caches.delete(k)
    await self.clients.claim()
  })())
})
// A new version waits until a page that is just starting asks for it.
self.addEventListener('message', (e) => { if (e.data === 'activate') self.skipWaiting() })
self.addEventListener('fetch', (e) => {
  const u = new URL(e.request.url)
  if (e.request.method !== 'GET' || u.origin !== location.origin) return
  e.respondWith((async () => {
    const path = u.pathname.endsWith('/') ? `${u.pathname}index.html` : u.pathname
    return (await (await caches.open(NAME)).match(u.origin + path)) ?? fetch(e.request)
  })())
})
