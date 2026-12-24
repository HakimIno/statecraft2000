import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { test } from 'node:test'
import { load, parse } from '../src/content.js'
import { pages } from '../src/pages.js'

const site = pages()

test('every link leads to a page, and to a place on it', () => {
  for (const [path, html] of site) {
    for (const [, href] of html.matchAll(/<a [^>]*href="([^"]+)"/g)) {
      const [to, id] = href.split('#')
      const target = to ? site.get(to) : html
      assert.ok(target, `${path} links to ${href}`)
      if (id) assert.ok(target.includes(`id="${id}"`), `${path} links to ${href}`)
    }
  }
})

test('every picture is there, in both sizes', () => {
  for (const [path, html] of site) {
    for (const [name] of html.matchAll(/\/img\/[\w-]+\.webp/g)) {
      assert.ok(existsSync(new URL(`../public${name}`, import.meta.url)), `${path} shows ${name}`)
    }
  }
})

test('a page has one heading of the first level, a title and a description', () => {
  for (const [path, html] of site) {
    assert.equal(html.match(/<h1[ >]/g)?.length, 1, path)
    assert.match(html, /<title>.+<\/title>/, path)
    assert.match(html, /name="description" content=".+"/, path)
  }
})

test('private points stay out of what a build writes', () => {
  const hidden = load({ mine: true }).points.filter((p) => p.private === 'true')
  assert.ok(hidden.length > 0)
  const all = [...site.values()].join()
  for (const point of hidden) assert.ok(!all.includes(point.title), point.file)
  assert.ok(!all.includes('docs/'), 'paths of the project are for whoever runs it')
  assert.ok(pages({ mine: true }).get('/improve/').includes(hidden[0].title))
})

test('links follow the folder that the site lies in', () => {
  const html = pages({ base: '/game/' }).get('/features/')
  assert.match(html, /href="\/game\/features\/roads\/"/)
  assert.doesNotMatch(html, /<a [^>]*href="\/(?!game\/)/)
})

test('a mistake in a file is named', () => {
  assert.throws(() => parse('title: ก\n\nข', 'x.md', []), /x\.md: no line of ---/)
  assert.throws(() => parse('title ก\n---\nข', 'x.md', []), /x\.md: "title ก"/)
  assert.throws(() => parse('title: ก\n---\nข', 'x.md', ['level']), /x\.md: level is missing/)
})
