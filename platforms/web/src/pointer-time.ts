/** Modern DOM stamps use the page's monotonic clock. Some older WebKit
 * versions count milliseconds since the Unix epoch. A slow delivery can
 * still be perfectly valid. Measuring it as a hold changes a tap to help. */
export function pointerTime(stamp: number, now: number, origin: number): number {
  const t = stamp > 1e12 ? stamp - origin : stamp
  // Coarse timestamps may round a fraction ahead of the event handler.
  // Unavailable or incompatible clocks fall back to the delivery time.
  return Number.isFinite(t) && t > 0 && t <= now + 100 ? Math.min(t, now) : now
}
