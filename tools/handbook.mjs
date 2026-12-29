#!/usr/bin/env node
// Create one portable, searchable HTML document from the tested site. Only
// following an explicit game or laboratory link needs the live site.
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import {readFileSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'

const [folder, output, site = 'https://deepshawn.github.io/project-infinity/'] = process.argv.slice(2)
assert(folder && output, 'node tools/handbook.mjs <dist> <output.html> [site-url]')
const url = new URL(site)
assert(url.protocol === 'https:' && !url.username && !url.password &&
  !url.search && !url.hash && url.pathname.endsWith('/') && !/["<>]/.test(site))
const read = path => readFileSync(join(folder, path), 'utf8').replace(/\r\n?/g, '\n')
let page = read('wiki.html')
let count = 0
for (const [pattern, kind, tag] of [
  [/<script type="module" crossorigin src="\.\/(assets\/wiki-[\w-]+\.js)"><\/script>/, 'script', 'script type="module"'],
  [/<link rel="stylesheet" crossorigin href="\.\/(assets\/wiki-[\w-]+\.css)">/, 'style', 'style']
]) {
  const match = pattern.exec(page)
  assert(match, 'Missing ' + kind)
  const body = read(match[1])
  assert(body && !body.toLowerCase().includes('</' + kind))
  const hash = createHash('sha256').update(body).digest('base64')
  const directive = kind + "-src 'self'"
  assert(page.includes(directive))
  page = page.replace(directive, kind + "-src 'sha256-" + hash + "'")
    .replace(pattern, () => '<' + tag + '>' + body + '</' + kind + '>')
  count++
}
page = page.replace(/<link rel="icon"[^>]+>/g, '')
  .replace(/<a ([^>]*?)href="\.\/([^"]*)"/g, (_, before, path) => {
    assert(/^(?:lab\.html|#w=[\w-]+|\?gpu=paper)?$/.test(path))
    return '<a ' + before + 'href="' + new URL(path, url).href + '"'
  })
assert(count === 2 && !/\b(?:src|href)="\.\//.test(page))
writeFileSync(output, page, {flag:'wx'})
console.log('Wiki', page.match(/<article /g)?.length, 'articles,', Buffer.byteLength(page), 'bytes')
