/** A same-origin reader over the game, with an independent way out even
 * when the offline copy is damaged. No second engine, worker or GPU device. */
export function handbook(finish: (code?: string) => void, key = ''): HTMLDialogElement {
  const modal = document.createElement('dialog')
  modal.className = 'handbook'
  modal.setAttribute('aria-label', '玩家 Wiki')
  const header = document.createElement('header')
  const title = document.createElement('b')
  title.textContent = '∞　玩家 Wiki'
  const back = document.createElement('button')
  back.type = 'button'
  back.textContent = '返回游戏'
  back.autofocus = true
  back.onclick = () => modal.close()
  header.append(title, back)
  const frame = document.createElement('iframe')
  frame.title = '掌中无限玩家手册'
  const chapter = /^[a-z][a-z0-9-]{0,47}$/.test(key) ? key : ''
  frame.src = './wiki.html' + (chapter ? '#' + chapter : '')
  const message = document.createElement('p')
  message.textContent = '正在打开手册。打不开时请联网修复离线副本。'
  let code: string | undefined
  frame.addEventListener('load', () => {
    const content = frame.contentDocument
    const win = frame.contentWindow
    if (!content || !win || !content.getElementById('chapters')) return
    message.hidden = true
    content.documentElement.classList.add('inside')
    // A field reference pauses the current activity. Avoid opening a second
    // world or navigating away from a half-written puzzle underneath it.
    if (chapter) {
      for (const link of content.querySelectorAll('a[href^="./#w="], a[href="./lab.html"]')) {
        const note = content.createElement('span')
        note.textContent = link.getAttribute('href') === './lab.html'
          ? '从首页打开技术实验室' : '回到首页的 Wiki 可打开这张练习卡。'
        link.replaceWith(note)
      }
    }
    // Apply the anchor after switching to the shorter embedded header.
    // The top-level history and the player's own bookmark remain untouched.
    if (chapter) content.getElementById(chapter)?.scrollIntoView()
    content.addEventListener('keydown', e => {
      if (e.key === 'Escape' && !e.isComposing && content.activeElement?.tagName !== 'INPUT') {
        e.preventDefault()
        modal.close()
      }
    })
    // Read only the pre-authored local game addresses. Never load the
    // game inside its own reader. Browser Back closes the whole handbook.
    content.addEventListener('click', e => {
      const link = (e.target as Element).closest('a')
      const path = link?.getAttribute('href')
      if (!path) return
      e.preventDefault()
      if (path.startsWith('#')) {
        const dest = content.getElementById(path.slice(1))
        if (dest) {
          win.history.replaceState(null, '', path)
          dest.scrollIntoView()
        }
      } else if (path === './lab.html') {
        location.assign(path)
      } else if (path === './') {
        modal.close()
      } else {
        const share = /^\.\/#w=([a-zA-Z0-9_-]+)$/.exec(path)
        if (share) {
          code = share[1]
          modal.close()
        }
      }
    })
  })
  modal.addEventListener('close', () => {
    modal.remove()
    finish(code)
  }, {once:true})
  modal.append(header, message, frame)
  document.body.append(modal)
  modal.showModal()
  return modal
}
