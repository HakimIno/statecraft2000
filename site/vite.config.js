import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'
import { pages } from './src/pages.js'

const root = fileURLToPath(new URL('.', import.meta.url))
const file = (path) => `${root}${path.slice(1)}index.html`

/** Hands Vite the pages that src/pages.js writes, as if they were files. */
function written() {
  let base, made
  return {
    name: 'statecraft-pages',
    config: () => ({
      build: { rollupOptions: { input: [...pages().keys()].map(file) } },
    }),
    configResolved(config) {
      base = config.base
    },
    buildStart() {
      made = new Map([...pages({ base })].map(([path, html]) => [file(path), html]))
    },
    resolveId: (id) => (made?.has(id) ? id : null),
    load: (id) => made?.get(id) ?? null,
    configureServer(server) {
      server.watcher.add(`${root}content`)
      server.watcher.on('all', (_, changed) => {
        if (changed.startsWith(`${root}content`)) server.ws.send({ type: 'full-reload' })
      })
      server.middlewares.use(async (request, response, next) => {
        const path = new URL(request.url, 'http://site').pathname
        try {
          // The person who runs this sees private points too. A build leaves them out.
          const html = pages({ base, mine: true }).get(`/${path.slice(base.length)}`)
          if (!html) return next()
          response.setHeader('Content-Type', 'text/html; charset=utf-8')
          response.end(await server.transformIndexHtml(request.url, html))
        } catch (error) {
          next(error)
        }
      })
    },
  }
}

export default defineConfig({
  // BASE=/name/ npm run build, for a site that lies in a folder.
  base: process.env.BASE ?? '/',
  appType: 'mpa',
  plugins: [written()],
})
