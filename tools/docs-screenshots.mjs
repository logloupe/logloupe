// Takes the screenshots used by the documentation pages (docs/images/) by
// driving the real desktop app through WebView2's remote debugging port. Use
// it only with a site built from synthetic data; never with client logs.
//
// The demo site these were taken from:
//   gen_log --size 150MB --days 7 --start 2026-11-08, ingested into a site
//   named example.com (hosts example.com and www.example.com, Europe/London),
//   with `geo update` run, a server set with `remote set` (never connected
//   to), and a sitemap fetched twice with a few entries changed in between,
//   so that the Sitemap changes report has something to show.
//
// 1. Close any running copy of the app (only one can run at a time), then:
//      set LOGLOUPE_DATA_DIR=<scratch dir containing that site>
//      set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333
//      target\release\logloupe-app.exe
// 2. node tools/docs-screenshots.mjs 9333 docs/images
//
// Nothing here shows the data folder or the path the app runs from: the
// Settings shot stops above the cards that do.

import { writeFileSync } from 'node:fs'

const [port, outDir] = process.argv.slice(2)
const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json()
const page = targets.find((t) => t.type === 'page')
if (!page) throw new Error('no page target')
const ws = new WebSocket(page.webSocketDebuggerUrl)
await new Promise((resolve, reject) => {
  ws.onopen = resolve
  ws.onerror = reject
})

let nextId = 0
const pending = new Map()
ws.onmessage = (event) => {
  const message = JSON.parse(event.data)
  const waiter = pending.get(message.id)
  if (!waiter) return
  pending.delete(message.id)
  message.error ? waiter.reject(new Error(message.error.message)) : waiter.resolve(message.result)
}
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const id = ++nextId
    pending.set(id, { resolve, reject })
    ws.send(JSON.stringify({ id, method, params }))
  })
const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

async function evaluate(expression) {
  const result = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? 'evaluate failed')
  return result.result.value
}

// The app's own settings are shared with the installed copy, so the default
// date range is set to what a new install has for the pictures and put back
// at the end.
const DAYS_KEY = 'logloupe.defaultDays'
const daysBefore = await evaluate(`localStorage.getItem('${DAYS_KEY}')`)
await evaluate(`localStorage.setItem('${DAYS_KEY}', '30')`)
await send('Page.reload')
await sleep(3000)

const WIDTH = 1320
const HEIGHT = 890
await send('Emulation.setDeviceMetricsOverride', { width: WIDTH, height: HEIGHT, deviceScaleFactor: 1.5, mobile: false })

async function shot(name, clip) {
  const params = { format: 'png' }
  if (clip) params.clip = { ...clip, scale: 1 }
  const { data } = await send('Page.captureScreenshot', params)
  writeFileSync(`${outDir}/${name}.png`, Buffer.from(data, 'base64'))
  console.log('saved', name)
}

await evaluate(`
  window.__t = {
    wait: (ms) => new Promise((r) => setTimeout(r, ms)),
    top: () => document.querySelector('main').scrollTo(0, 0),
    nav: async (label) => {
      const b = [...document.querySelectorAll('nav button')].find((x) => x.textContent.trim() === label)
      if (!b) throw new Error('no nav item ' + label)
      b.click()
      await window.__t.wait(300)
      await window.__t.settled()
      window.__t.top()
    },
    // Wait until no report is loading and tables have rendered.
    settled: async () => {
      for (let i = 0; i < 600; i++) {
        await window.__t.wait(250)
        const busy = document.body.innerText.includes('Running report') || document.querySelector('.opacity-60')
        if (!busy && document.querySelector('table')) return
      }
    },
    // A manage screen: no report table to wait for.
    open: async (label) => {
      const b = [...document.querySelectorAll('nav button')].find((x) => x.textContent.trim() === label)
      if (!b) throw new Error('no nav item ' + label)
      b.click()
      await window.__t.wait(1500)
      window.__t.top()
    },
    type: (input, value) => {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set
      setter.call(input, value)
      input.dispatchEvent(new Event('input', { bubbles: true }))
      input.dispatchEvent(new Event('change', { bubbles: true }))
    },
    button: (text, root = document) => [...root.querySelectorAll('button')].find((b) => b.textContent.trim() === text),
    rect: (el) => {
      const b = el.getBoundingClientRect()
      return { x: b.x, y: b.y, width: b.width, height: b.height }
    },
    table: (title) => [...document.querySelectorAll('main section')].find((s) => s.querySelector('h3')?.textContent.trim() === title),
    card: (title) => [...document.querySelectorAll('section')].find((s) => s.querySelector('h2')?.textContent.trim() === title),
  }
  true
`)
await evaluate(`window.__t.settled()`)

// Put the pointer over a chart point so the legend shows real values.
async function hoverChart(fraction = 0.72) {
  const box = await evaluate(`(() => { const o = document.querySelector('.u-over'); return o ? window.__t.rect(o) : null })()`)
  if (!box) return
  await send('Input.dispatchMouseEvent', {
    type: 'mouseMoved',
    x: Math.round(box.x + box.width * fraction),
    y: Math.round(box.y + box.height * 0.45),
  })
  await sleep(300)
}
const parkPointer = () => send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 700, y: 30 })

/** One report screen as it opens. */
async function report(label, name, { chart = false } = {}) {
  await evaluate(`window.__t.nav(${JSON.stringify(label)})`)
  if (chart) await hoverChart()
  await sleep(300)
  await shot(name)
  if (chart) await parkPointer()
}

// Traffic
await report('Overview', 'overview', { chart: true })
await report('Sources', 'sources')
await report('AI referrals', 'ai-referrals')

// Bots
await report('All bots', 'bots', { chart: true })
await report('AI crawlers', 'ai-crawlers')
await report('Fake bots', 'fake-bots')
// The same page with rows ticked and the nginx list showing.
await evaluate(`(async () => {
  const s = window.__t.table('By IP')
  const boxes = [...s.querySelectorAll('tbody input[type=checkbox]')].slice(0, 5)
  for (const b of boxes) { b.click(); await window.__t.wait(60) }
  await window.__t.wait(200)
  window.__t.button('nginx deny', s).click()
  await window.__t.wait(900)
  s.scrollIntoView({ block: 'start' })
  await window.__t.wait(300)
})()`)
await shot('block-list')

// SEO
await report('Crawl overview', 'crawl-overview', { chart: true })
await report('Crawl waste', 'crawl-waste')
await report('Googlebot split', 'googlebot', { chart: true })
await report('Uncrawled URLs', 'uncrawled')
await evaluate(`(async () => { window.__t.table('Problems').scrollIntoView({ block: 'start' }); await window.__t.wait(300) })()`)
await shot('uncrawled-problems')
await report('Orphan URLs', 'orphan-urls')
await report('Sitemap changes', 'sitemap-changes')

// Abuse
await report('Bursts', 'bursts')
await report('Status codes', 'status-codes', { chart: true })
await report('Top IPs', 'top-ips')
await report('Query strings', 'query-strings')
await report('Requests', 'requests')

// The filter bar open, with one filter in force.
await evaluate(`(async () => {
  await window.__t.nav('All bots')
  window.__t.button('Filters').click()
  await window.__t.wait(300)
  window.__t.type(document.querySelector('#report-filters input[placeholder="googlebot"]'), 'googlebot')
  window.__t.button('Apply').click()
  await window.__t.wait(600)
  await window.__t.settled()
})()`)
await shot('filters', { x: 224, y: 0, width: WIDTH - 224, height: 430 })
await evaluate(`(async () => {
  window.__t.button('Clear all').click()
  await window.__t.wait(400)
  ;[...document.querySelectorAll('header button')].find((b) => b.textContent.trim().startsWith('Filters')).click()
  await window.__t.wait(300)
  await window.__t.settled()
})()`)

// Manage screens
await evaluate(`window.__t.open('Sites')`)
await shot('sites')
// The site's form, then its Known URLs panel. The address box is filled in
// with an example: the demo sitemap was served from this computer.
await evaluate(`(async () => {
  document.querySelector('button[aria-label="Edit site"]').click()
  await window.__t.wait(1200)
})()`)
await evaluate(`(async () => {
  window.__t.type(window.__t.card('Known URLs').querySelector('input[type=url]'), 'https://www.example.com/sitemap_index.xml')
  await window.__t.wait(300)
})()`)
await shot('site-edit')
const panel = await evaluate(`(async () => {
  const card = window.__t.card('Known URLs')
  card.scrollIntoView({ block: 'center' })
  await window.__t.wait(500)
  return window.__t.rect(card)
})()`)
await shot('known-urls-panel', { x: panel.x - 16, y: panel.y - 16, width: panel.width + 32, height: panel.height + 32 })
await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
await sleep(600)

await evaluate(`window.__t.open('Ingest')`)
await shot('ingest')

await evaluate(`window.__t.open('Storage')`)
await shot('storage')

// Settings, down to the default date range. The cards below it show where
// the app is installed and where its data is.
await evaluate(`window.__t.open('Settings')`)
const settings = await evaluate(`(() => {
  const main = window.__t.rect(document.querySelector('main'))
  const last = window.__t.rect(window.__t.card('Default date range'))
  return { x: main.x, y: main.y, width: main.width, height: Math.min(last.y + last.height + 8 - main.y, ${HEIGHT} - main.y) }
})()`)
await shot('settings', settings)

await evaluate(
  daysBefore === null
    ? `localStorage.removeItem('${DAYS_KEY}')`
    : `localStorage.setItem('${DAYS_KEY}', ${JSON.stringify(daysBefore)})`,
)

ws.close()
