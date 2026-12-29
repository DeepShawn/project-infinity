// The whole handbook is readable without JavaScript. No player data, history
// state, service worker registration or network access is needed to search it.
declare const __BUILD__: string

const find = <E extends HTMLElement>(id: string) => document.getElementById(id) as E
const query = find<HTMLInputElement>('q')
const status = find('matches')
const clear = find('clear')
const links = Array.from(document.querySelectorAll<HTMLAnchorElement>('nav a'))
const sections = Array.from(document.querySelectorAll('section'))
const byStation = new Map(Array.from(document.querySelectorAll<HTMLAnchorElement>('.stations a'),
  link => [link.hash.slice(1), link.querySelector('span')!.textContent!.trim()]))
const fold = (value: string) => value.normalize('NFKC').toLowerCase().replace(/\s+/g, '')
const index = Array.from(document.querySelectorAll('article'), card => {
  const preview = card.cloneNode(true) as HTMLElement
  for (const hidden of preview.querySelectorAll('details.answer, .stations')) hidden.remove()
  const text = [preview.textContent, card.dataset.alias, byStation.get(card.id)].join(' ')
  return {card, text: fold(text)}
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
