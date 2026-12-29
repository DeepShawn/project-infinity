import {readFileSync} from 'node:fs'

// Obtain the canonical order from the game's stage registry, independently
// of the headings and aliases chosen by the handbook editor.
const source = readFileSync(new URL('../../../game/src/levels.rs', import.meta.url), 'utf8')
export const rooms = Array.from(
  source.matchAll(/^\s*Stage\s*\{\s*id:\s*"([^"]+)",\s*name:\s*"([^"]+)"/gm),
  m => ({id:'room-'+m[1]!,level:m[2]!})
)
