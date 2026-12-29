// The whole handbook is readable without JavaScript. No player data, history
// state, service worker registration or network access is needed to search it.
declare const __BUILD__: string

const find = <E extends HTMLElement>(id: string) => document.getElementById(id) as E
const query = find<HTMLInputElement>('q')
const status = find('matches')
const direct = find<HTMLAnchorElement>('direct')
const destinations = new Map<string, HTMLElement>()
const clear = find('clear')
const links = Array.from(document.querySelectorAll<HTMLAnchorElement>('nav a'))
const sections = Array.from(document.querySelectorAll('section'))
const byStation = new Map(Array.from(document.querySelectorAll<HTMLAnchorElement>('.stations a'),
  link => [link.hash.slice(1), link.querySelector('span')!.textContent!.trim()]))
const fold = (value: string) => value.normalize('NFKC').toLowerCase().replace(/\s+/g, '')
const index = Array.from(document.querySelectorAll('article'), card => {
  const preview = card.cloneNode(true) as HTMLElement
  for (const hidden of preview.querySelectorAll('details.answer, .stations, .room-list')) hidden.remove()
  const station = byStation.get(card.id)
  if (station) destinations.set(station, card)
  // A bare two-digit number selects a station. Chamber numbers include 第.
  const title = card.querySelector('h3')!.textContent!.trim()
  if (card.id.startsWith('room-') && title.startsWith('第')) {
    const [number, name] = title.split('　')
    const numbers = card.dataset.alias?.split(/\s+/).filter(s => /^第.+[关间]$/.test(s)) ?? []
    for (const key of [name, number, title, ...numbers]) destinations.set(fold(key), card)
  }
  const text = [preview.textContent, card.dataset.alias, station].join(' ')
  return {card, text: fold(text)}
})

// One bookmark per handbook location. A stored value can only select a
// published article, never navigate to arbitrary content or open an answer.
const bookmark = find<HTMLAnchorElement>('bookmark')
const pinKey = 'infinity-wiki:' + location.pathname
const places = index.map(({card}) => {
  const heading = card.querySelector('h3')!
  const title = heading.textContent!.trim()
  const bar = document.createElement('div')
  bar.className = 'topic'
  heading.before(bar)
  const pin = document.createElement('button')
  pin.className = 'pin'
  pin.type = 'button'
  pin.setAttribute('aria-label', title + '的书签')
  pin.onclick = () => {
    const next = pinned === card.id ? '' : card.id
    const y = pin.getBoundingClientRect().top
    let saved = true
    try {
      if (next) localStorage.setItem(pinKey, next)
      else localStorage.removeItem(pinKey)
    } catch { saved = false }
    mark(next, saved)
    // The bookmark above the contents may have just taken up a line.
    // Keep the article being read at its original position.
    scrollBy(0, pin.getBoundingClientRect().top - y)
  }
  bar.append(heading, pin)
  return {pin, title, id: card.id}
})
let pinned = ''
function mark(key: string, saved = true) {
  const place = places.find(p => p.id === key)
  pinned = place?.id ?? ''
  bookmark.hidden = !place
  if (place) {
    bookmark.href = '#' + place.id
    bookmark.textContent = (saved ? '书签' : '临时书签') + '　·　' + place.title + '　↓'
  } else {
    bookmark.removeAttribute('href')
    bookmark.textContent = ''
  }
  for (const {id, pin} of places) {
    const active = pinned === id
    pin.setAttribute('aria-pressed', String(active))
    pin.textContent = active ? (saved ? '已标记' : '仅本次') : '放书签'
  }
}
let last = ''
try { last = localStorage.getItem(pinKey) ?? '' } catch { /* file URLs or private browsing */ }
mark(last)
window.addEventListener('storage', e => {
  if (!e.key || e.key === pinKey) mark(e.newValue ?? '')
})

function filter() {
  const keys = query.value.trim().split(/\s+/).map(fold).filter(Boolean)
  let count = 0
  for (const {card, text} of index) {
    card.hidden = !keys.every(k => text.includes(k))
    if (!card.hidden) count++
  }
  for (const section of sections) {
    section.hidden = !section.querySelector('article:not([hidden])')
    links.find(link => link.hash === '#' + section.id)!.hidden = section.hidden
  }
  const target = destinations.get(keys.join(''))
  direct.hidden = !target || target.hidden
  if (target && !target.hidden) {
    direct.href = '#' + target.id
    direct.textContent = '直达　' + target.querySelector('h3')!.textContent!.trim() + '　↓'
  } else {
    direct.removeAttribute('href')
    direct.textContent = ''
  }
  find('chapters').hidden = !count
  clear.hidden = !query.value
  status.textContent = keys.length === 0 ? '' : count
    ? '找到 ' + count + ' 条。清空后可以看全部。'
    : '没有找到。试试更短的词，比如「沙盒」或「星印」。'
}
function reset() {
  query.value = ''
  filter()
}
function escape() {
  reset()
  query.focus({preventScroll: true})
}
query.addEventListener('input', filter)
clear.addEventListener('click', escape)
query.addEventListener('keydown', e => {
  if (e.isComposing) return
  if (e.key === 'Escape') escape()
  if (e.key === 'Enter' && query.value.trim()) {
    if (!direct.hidden) {
      query.blur()
      direct.click()
      return
    }
    const first = document.querySelector<HTMLElement>('article:not([hidden])')
    if (first) {
      query.blur()
      first.scrollIntoView()
    }
  }
})
// A filtered page can point at another entry. Reveal its section before
// following the ordinary anchor, including same-fragment and back navigation.
document.addEventListener('click', e => {
  const link = (e.target as Element).closest<HTMLAnchorElement>('a[href^="#"]')
  if (!link || !query.value || e.ctrlKey || e.metaKey || e.shiftKey) return
  const to = find(link.hash.slice(1))
  if (to?.closest('[hidden]') || link.hash === '#top' || link.classList.contains('first')) reset()
})
window.addEventListener('hashchange', () => {
  const target = find(location.hash.slice(1))
  if (target?.closest('[hidden]')) {
    reset()
    target.scrollIntoView()
  }
})
let queued = false
function markChapter() {
  queued = false
  const current = sections.filter(s => !s.hidden && s.getBoundingClientRect().top <= 128).pop()
  for (const link of links) {
    if (current && link.hash === '#' + current.id) link.setAttribute('aria-current', 'location')
    else link.removeAttribute('aria-current')
  }
}
document.addEventListener('scroll', () => {
  if (!queued) requestAnimationFrame(markChapter)
  queued = true
}, {passive: true})
find('edition').textContent = __BUILD__
query.parentElement!.hidden = false
window.addEventListener('pageshow', filter)
filter()
markChapter()
export {}
