// A single network retry is shared by recovery and full reload. Do not
// stitch bytes from a compressed representation or trust a loose 206.
export async function tail(response: Response, at: number, total: number) {
  const length = response.headers.get('content-length')
  const encoding = response.headers.get('content-encoding')
  const extent = response.headers.get('content-range')
  if (response.status !== 206 || !response.body || !Number.isSafeInteger(at) || at <= 0 ||
      !Number.isSafeInteger(total) || at >= total ||
      (encoding && encoding.toLowerCase() !== 'identity') ||
      (length !== null && length !== String(total - at)) ||
      extent?.toLowerCase() !== `bytes ${at}-${total - 1}/${total}`) {
    await response.body?.cancel().catch(() => {})
    throw new TypeError('续传位置不符')
  }
  return response.body
}
