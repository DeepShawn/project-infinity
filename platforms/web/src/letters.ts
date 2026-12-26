import letters from '../../../assets/fonts/letters.otf?url'

/**
 * Start only after a visible frame. The engine has full-width local dot
 * letters for every character in the second face. A delayed response won't
 * block input or shift text. Allow a single retry after a network failure.
 */
export async function extendFont(attach: (data: Uint8Array) => void): Promise<void> {
  for (let attempt = 0; attempt < 2; attempt++) {
    if (attempt) {
      await new Promise<void>(resolve => setTimeout(resolve, 1800))
      if (!navigator.onLine) await new Promise<void>(resolve =>
        window.addEventListener('online', () => resolve(), {once: true}))
    }
    const controller = new AbortController()
    const timer = setTimeout(() => controller.abort(), 25000)
    let data: Uint8Array
    try {
      const response = await fetch(letters, {signal: controller.signal, cache: attempt ? 'reload' : 'default'})
      if (!response.ok || Number(response.headers.get('content-length')) > 1048576)
        throw new Error('字库下载失败')
      data = new Uint8Array(await response.arrayBuffer())
      if (data.length > 1048576 || data.length < 4) throw new Error('字库长度有误')
    } catch {
      if (attempt) console.warn('扩展字库暂不可用，继续使用内置点阵')
      continue
    } finally {
      clearTimeout(timer)
    }
    // Keep a network callback from interrupting presentation of the first
    // interactive frame. Deadlines are optional on WebKit.
    if (typeof window.requestIdleCallback === 'function') {
      await new Promise<void>(resolve => window.requestIdleCallback(() => resolve(), {timeout: 1000}))
    } else {
      await new Promise<void>(resolve => requestAnimationFrame(() => resolve()))
    }
    try {
      attach(data)
    } catch (e) {
      console.warn('扩展字库格式有误，继续使用内置点阵', e)
    }
    return
  }
}
