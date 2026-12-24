// Reads what the site says from content/. A file opens with lines of `key: value`,
// then `---`, then Markdown. A mistake in a file stops the build and names the file.
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { marked } from 'marked'

const root = fileURLToPath(new URL('..', import.meta.url))

export const GROUPS = ['สร้างเมือง', 'บริหารประเทศ', 'โลกของเกม']
export const LEVELS = { 1: 'ทำก่อน', 2: 'ควรทำ', 3: 'ไว้ทีหลัง' }
export const WORK = { todo: 'ยังไม่เริ่ม', started: 'กำลังทำ', done: 'เสร็จแล้ว' }
export const PLAY = { playable: 'เล่นได้แล้ว', partial: 'ทำไปแล้วบางส่วน', planned: 'ยังไม่ได้ทำ' }

export function parse(text, file, needed) {
  const at = text.indexOf('\n---\n')
  if (at < 0) throw new Error(`${file}: no line of --- after the keys`)
  const entry = {}
  for (const line of text.slice(0, at).split('\n').filter(Boolean)) {
    const colon = line.indexOf(':')
    if (colon < 1) throw new Error(`${file}: "${line}" is not "key: value"`)
    entry[line.slice(0, colon).trim()] = line.slice(colon + 1).trim()
  }
  for (const key of needed) if (!entry[key]) throw new Error(`${file}: ${key} is missing`)
  // A wide table scrolls by itself on a phone.
  entry.html = marked
    .parse(text.slice(at + 5))
    .replaceAll('<table>', '<div class="table"><table>')
    .replaceAll('</table>', '</table></div>')
  return entry
}

function folder(name, needed) {
  const files = readdirSync(`${root}content/${name}`).filter((f) => f.endsWith('.md'))
  return files.map((f) => {
    const file = `content/${name}/${f}`
    return { slug: f.slice(0, -3), file, ...parse(readFileSync(root + file, 'utf8'), file, needed) }
  })
}

function oneOf(entry, key, allowed) {
  const known = Array.isArray(allowed) ? allowed : Object.keys(allowed)
  if (!known.includes(entry[key])) {
    throw new Error(`${entry.file}: ${key} is "${entry[key]}", not one of ${known.join(', ')}`)
  }
}

/** Everything the pages show. Private points come along only where `mine` is set. */
export function load({ mine = false } = {}) {
  const features = folder('features', ['title', 'lead', 'group', 'order', 'picture', 'alt', 'state'])
  features.sort((a, b) => a.order - b.order)
  for (const f of features) {
    oneOf(f, 'group', GROUPS)
    oneOf(f, 'state', PLAY)
    if (!existsSync(`${root}public/img/${f.picture}.webp`)) {
      throw new Error(`${f.file}: there is no picture public/img/${f.picture}.webp`)
    }
  }
  const slugs = features.map((f) => f.slug)
  const points = folder('improve', ['title', 'system', 'level', 'state', 'found'])
    .filter((p) => mine || p.private !== 'true')
    .sort((a, b) => (a.state === 'done') - (b.state === 'done') || a.level - b.level || a.slug.localeCompare(b.slug))
  for (const p of points) {
    oneOf(p, 'system', slugs)
    oneOf(p, 'level', LEVELS)
    oneOf(p, 'state', WORK)
  }
  for (const f of features) f.open = points.filter((p) => p.system === f.slug && p.state !== 'done')
  return { features, points, updates: marked.parse(readFileSync(`${root}content/updates.md`, 'utf8')) }
}
