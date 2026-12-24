// Every page of the site as finished HTML, by its path.
import { GROUPS, LEVELS, PLAY, WORK, load } from './content.js'

const NAV = [
  ['/', 'เกี่ยวกับเกม'],
  ['/features/', 'ระบบในเกม'],
  ['/improve/', 'จุดที่ต้องปรับปรุง'],
  ['/updates/', 'บันทึกการพัฒนา'],
]

// The hours of the hero. All five pictures come from one camera.
const HOURS = [
  { at: 6.2, name: 'หมอกเช้า' },
  { at: 9, name: 'ฟ้าใส' },
  { at: 17.8, name: 'แดดเย็น' },
  { at: 20, name: 'กลางคืน' },
  { at: 23, name: 'ฝนตก' },
]

const esc = (text) =>
  String(text).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c])

const day = ({ found, file }) => {
  const date = new Date(`${found}T00:00:00Z`)
  if (Number.isNaN(date.getTime())) throw new Error(`${file}: found is "${found}", not a day such as 2026-12-24`)
  return date.toLocaleDateString('th-TH-u-ca-gregory', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' })
}

/** All pages for a site that lies under `base`. */
export function pages({ base = '/', mine = false } = {}) {
  const { features, points, updates } = load({ mine })
  const feature = (slug) => features.find((f) => f.slug === slug)
  const to = (path) => base.replace(/\/$/, '') + path
  const open = points.filter((p) => p.state !== 'done')

  const pic = (name, alt, { width = 1920, sizes = '100vw', more = 'loading="lazy"' } = {}) =>
    `<img src="/img/${name}.webp" srcset="/img/${name}-s.webp 960w, /img/${name}.webp ${width}w" sizes="${sizes}" alt="${esc(alt)}" ${more}>`

  const nav = (here) =>
    NAV.map(([path, name]) => {
      const current = path === here ? ' aria-current="page"' : path !== '/' && here.startsWith(path) ? ' aria-current="true"' : ''
      return `<a href="${to(path)}"${current}>${name}</a>`
    }).join('')

  const page = (path, { title, text, picture = 'hour-3', kind }, body) => `<!doctype html>
<html lang="th">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(title)}</title>
<meta name="description" content="${esc(text)}">
<meta property="og:title" content="${esc(title)}">
<meta property="og:description" content="${esc(text)}">
<meta property="og:image" content="${to(`/img/${picture}-s.webp`)}">
<meta name="theme-color" content="#1E1D2A">
<link rel="icon" href="/icon.svg" type="image/svg+xml">
<link rel="preload" href="/fonts/google-sans.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/src/site.css">
<script type="module" src="/src/main.js"></script>
</head>
<body class="${kind}">
<a class="skip" href="#content">ข้ามไปที่เนื้อหา</a>
<header class="bar"><a class="name" href="${to('/')}">Statecraft 2000</a><nav aria-label="เมนูหลัก">${nav(path)}</nav></header>
<main id="content">${body}</main>
<footer class="foot">
<p class="name">Statecraft 2000</p>
<nav aria-label="เมนูท้ายหน้า">${nav(path)}</nav>
<p>เกมนี้กำลังพัฒนาอยู่ ภาพทุกภาพในเว็บถ่ายจากตัวเกมจริง หน้าตาและกติกาอาจเปลี่ยนไปก่อนวางจำหน่าย</p>
</footer>
</body>
</html>`

  const clock = (at) => {
    const minutes = Math.round(at * 60)
    return `${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`
  }

  const hero = `<section class="hero" data-hours="${esc(JSON.stringify(HOURS))}">
<div class="sky">${HOURS.map(({ name }, i) =>
    i === 3
      ? pic('hour-3', 'เมืองริมทะเลจากในเกม มีตึกจอมังกรทองอยู่กลางเมือง', { width: 2560, more: 'fetchpriority="high"' })
      : `<img data-hour="${i}" alt="" hidden>`,
  ).join('')}</div>
<div class="hero-text">
<h1>Statecraft 2000</h1>
<p>เริ่มจากท่าเรือหนึ่งแห่งในวันแรกของปี 2000 แล้วสร้างให้เป็นประเทศที่ผู้คนอยากย้ายมาอยู่</p>
<a class="button" href="${to('/features/')}">ดูระบบในเกม</a>
</div>
<div class="hours" hidden>
<p class="now"><output for="hour">${clock(20)}</output> <span>กลางคืน</span></p>
<label class="hidden" for="hour">เลื่อนเวลาของเมือง</label>
<input id="hour" type="range" min="0" max="4" step="0.05" value="3">
<div class="stops">${HOURS.map(({ name }, i) => `<button type="button" data-stop="${i}">${name}</button>`).join('')}</div>
</div>
</section>`

  const grow = [
    ['grow-0', 'มกราคม 2000', 'ท่าเรือหนึ่งแห่งกับถนนหนึ่งเส้น'],
    ['grow-1', 'มิถุนายน 2002', 'บ้านแถว ร้านค้า และตึกชุดแรก'],
    ['grow-2', 'กรกฎาคม 2006', 'ย่านตึกสูงริมอ่าว ท่าเรือมีเครนเพิ่ม'],
  ]

  const blocks = [
    ['roads', 'ถนนเป็นเส้นโค้งอิสระ ลากไปทางไหนก็ได้ ตัดกันก็เป็นแยก ยกระดับก็ข้ามกันได้ ก่อนสั่งสร้าง เกมจะบอกราคาและอาคารที่ต้องรื้อ'],
    ['zones', 'คุณบอกได้ว่าตรงไหนเป็นบ้าน ร้านค้า หรือโรงงาน แต่ละอาคารจะเลือกเองว่าต้องใช้ที่ดินกี่ช่อง ถนนเส้นเดียวจึงมีทั้งบ้านหลังเล็กและตึกใหญ่'],
    ['treasury', 'เก็บภาษีสูง คลังมีเงินแต่คนไม่อยากย้ายมา เก็บต่ำ เมืองโตเร็วแต่ต้องระวังค่าดูแลถนนและโรงพยาบาล ทุกเดือนมีบัญชีให้ดูครบทุกบรรทัด'],
    ['rivals', 'อีกสามประเทศบริหารโดย AI ด้วยกติกาเดียวกับคุณ ถ้าที่อื่นอยู่ดีกว่า คนของคุณจะย้ายไป ครบ 20 ปีจึงรู้ว่าใครบริหารได้ดีที่สุด'],
  ]

  const countries = [
    ['china', 'จีน', 'อาคารหลากหลายที่สุด', '55% 50%'],
    ['japan', 'ญี่ปุ่น', 'อาคารผอมสูงและหลังคากระเบื้อง', '48% 50%'],
    ['korea', 'เกาหลีใต้', 'ตึกบนฐานกว้างและบ้านอิฐ', '50% 50%'],
    ['singapore', 'สิงคโปร์', 'สวนลอยฟ้าและตึกแถวโบราณ', '46% 50%'],
  ]

  const gallery = [
    ['night', 'ตึกจอและลูกโลกแสงตอนสองทุ่ม'],
    ['snow', 'หิมะตกในเมืองญี่ปุ่นตอนแปดโมงเช้า'],
    ['suburb', 'ชานเมืองจีนตอนห้าโมงเย็น'],
    ['countries', 'สี่ประเทศบนแผนที่สี่ทะเล'],
    ['new-game', 'ตั้งเกมใหม่บนแผนที่หมู่เกาะ'],
    ['land-value', 'ราคาที่ดินไล่จากใจกลางเมืองออกไป'],
  ]

  const home = page('/', {
    title: 'Statecraft 2000 เกมสร้างเมืองและบริหารประเทศ',
    text: 'เกมสร้างเมืองที่คุณวางถนน กำหนดเขต และตั้งภาษี ส่วนผู้คนกับเอกชนตัดสินใจเอง',
    kind: 'dark home',
  }, `${hero}
<section class="say">
<h2>คุณวางกติกา ผู้คนตัดสินใจเอง</h2>
<p>คุณวางถนน กำหนดเขต ตั้งภาษี และลงทุนโรงพยาบาล ส่วนครอบครัว ร้านค้า และบริษัทก่อสร้างจะคิดเองว่าจะย้ายมา จะเปิดร้าน หรือจะรอก่อน เมืองที่ได้จึงไม่เหมือนกันสักครั้ง</p>
</section>
<section class="grow">
<h2>อ่าวเดียวกัน หกปีต่อมา</h2>
<ol>${grow.map(([name, date, text]) => `<li>${pic(name, `${date} ${text}`, { sizes: '(min-width: 800px) 50vw, 100vw' })}<h3>${date}</h3><p>${text}</p></li>`).join('')}</ol>
<p class="note">เมืองในภาพ AI เป็นผู้บริหารตั้งแต่ต้น <a href="${to('/features/harbour/')}">อ่านเรื่องการเริ่มเมืองที่ท่าเรือ</a></p>
</section>
${blocks.map(([slug, text]) => {
    const f = feature(slug)
    const name = slug === 'rivals' ? 'countries' : f.picture
    return `<section class="block">${pic(name, slug === 'rivals' ? 'แผนที่สี่ประเทศแบ่งสีตามพรมแดน' : f.alt, { sizes: '(min-width: 1500px) 1400px, 100vw' })}
<h2>${esc(f.title)}</h2><div><p>${text}</p><a href="${to(`/features/${slug}/`)}">อ่านรายละเอียด<span class="hidden">เรื่อง${esc(f.title)}</span></a></div></section>`
  }).join('')}
<section class="lands">
<h2>สี่ประเทศ สี่หน้าตา</h2>
<ul>${countries.map(([name, land, text, at]) => `<li>${pic(name, `เมืองแบบ${land}ในเกม`, { sizes: '(min-width: 800px) 45vw, 100vw', more: `loading="lazy" style="object-position:${at}"` })}<div><h3>${land}</h3><p>${text}</p></div></li>`).join('')}</ul>
</section>
<section class="gallery">
<div class="gallery-head"><h2>ภาพจากในเกม</h2><p class="turn" hidden><button type="button" data-turn="-1">ก่อนหน้า</button><button type="button" data-turn="1">ถัดไป</button></p></div>
<ul tabindex="0" aria-label="ภาพจากในเกม เลื่อนไปทางข้างได้">${gallery.map(([name, text]) => `<li><figure>${pic(name, text, { sizes: '(min-width: 800px) 60vw, 85vw' })}<figcaption>${text}</figcaption></figure></li>`).join('')}</ul>
</section>
<section class="state">
<div><h2>เกมยังไม่เสร็จ และเราบอกตรง ๆ ว่าขาดอะไร</h2>
<p>ตอนนี้เล่นได้ครบหนึ่งวาระ 20 ปี เหลืออีก ${open.length} จุดที่อยากทำให้ดีขึ้น เรื่องที่จะทำก่อนมีดังนี้</p>
<a class="button" href="${to('/improve/')}">ดูทั้ง ${open.length} จุด</a></div>
<ul>${open.filter((p) => p.level === '1').map((p) => `<li><a href="${to('/improve/')}#${p.slug}">${esc(p.title)}</a></li>`).join('')}</ul>
</section>`)

  const index = page('/features/', {
    title: 'ระบบในเกม Statecraft 2000',
    text: `${features.length} ระบบของเกม ตั้งแต่ท่าเรือแรกจนถึงการแข่งกันของสี่ประเทศ`,
    kind: 'dark',
  }, `<div class="top"><h1>ระบบในเกม</h1><p>เกมมี ${features.length} ระบบหลัก แต่ละหน้าบอกว่าทำงานอย่างไร ผู้เล่นคุมอะไรได้ และยังขาดอะไร</p></div>
${GROUPS.map((group) => `<section class="group"><h2>${group}</h2><ul>${features.filter((f) => f.group === group).map((f) => `<li><a href="${to(`/features/${f.slug}/`)}">${pic(f.picture, f.alt, { sizes: '(min-width: 1000px) 38vw, 100vw' })}<h3>${esc(f.title)}</h3></a><p>${esc(f.lead)}</p>${f.state === 'playable' ? '' : `<p class="mark">${PLAY[f.state]}</p>`}</li>`).join('')}</ul></section>`).join('')}`)

  const detail = (f, i) => {
    const next = features[(i + 1) % features.length]
    return page(`/features/${f.slug}/`, { title: `${f.title} | Statecraft 2000`, text: f.lead, picture: f.picture, kind: 'light' },
      `<div class="lead"><h1>${esc(f.title)}</h1><p>${esc(f.lead)}</p></div>
<div class="wide">${pic(f.picture, f.alt, { sizes: '(min-width: 1500px) 1400px, 100vw', more: 'fetchpriority="high"' })}</div>
<div class="read"><article class="prose">${f.html}</article>
<aside><h2>สถานะ</h2><p class="mark">${PLAY[f.state]}</p>
<h2>จุดที่ต้องปรับปรุง</h2>
${f.open.length ? `<ul>${f.open.map((p) => `<li><a href="${to('/improve/')}#${p.slug}">${esc(p.title)}</a></li>`).join('')}</ul>` : '<p>ยังไม่มีจุดที่บันทึกไว้ในระบบนี้</p>'}
${mine && f.docs ? `<h2>เอกสารในโปรเจกต์</h2><p class="path">${esc(f.docs)}</p>` : ''}</aside></div>
<a class="next" href="${to(`/features/${next.slug}/`)}">${pic(next.picture, '', {})}<span>ระบบถัดไป<strong>${esc(next.title)}</strong></span></a>`)
  }

  const chips = (name, legend, options) =>
    `<fieldset><legend>${legend}</legend>${[['', 'ทั้งหมด'], ...options].map(([value, text], i) => `<label><input type="radio" name="${name}" value="${value}"${i ? '' : ' checked'}><span>${text}</span></label>`).join('')}</fieldset>`

  const improve = page('/improve/', {
    title: 'จุดที่ต้องปรับปรุง | Statecraft 2000',
    text: 'รายการสิ่งที่เกมยังขาดและอยากทำให้ดีขึ้น แยกตามระบบและความสำคัญ',
    kind: 'light',
  }, `<div class="lead"><h1>จุดที่ต้องปรับปรุง</h1><p>รวมสิ่งที่เกมยังขาด ตอนนี้เป็นอย่างไร และควรเป็นอย่างไร เรียงจากเรื่องที่ควรทำก่อน</p></div>
<form class="filter" hidden>
${chips('level', 'ความสำคัญ', Object.entries(LEVELS))}
<label class="pick">ระบบ <select name="system"><option value="">ทุกระบบ</option>${features.filter((f) => points.some((p) => p.system === f.slug)).map((f) => `<option value="${f.slug}">${esc(f.title)}</option>`).join('')}</select></label>
<p role="status"></p>
</form>
<ol class="points">${points.map((p) => `<li id="${p.slug}" data-level="${p.level}" data-system="${p.system}" data-state="${p.state}">
<p class="level">${LEVELS[p.level]}</p>
<div><h2>${esc(p.title)}</h2>
<p class="about"><a href="${to(`/features/${p.system}/`)}">${esc(feature(p.system).title)}</a><span>${WORK[p.state]}</span><span>บันทึกเมื่อ ${day(p)}</span>${p.private === 'true' ? '<span>เห็นเฉพาะตอนเปิดในเครื่อง</span>' : ''}</p></div>
<div class="prose">${p.html}</div></li>`).join('')}</ol>
<p class="none" hidden>ไม่มีจุดที่ตรงกับตัวเลือกนี้ ลองเลือก "ทั้งหมด"</p>
<section class="overview"><h2>ภาพรวมทุกระบบ</h2><div class="table"><table><thead><tr><th>ระบบ</th><th>สถานะ</th><th>จุดที่เหลือ</th></tr></thead><tbody>${features.map((f) => `<tr><td><a href="${to(`/features/${f.slug}/`)}">${esc(f.title)}</a></td><td>${PLAY[f.state]}</td><td>${f.open.length || 'ไม่มี'}</td></tr>`).join('')}</tbody></table></div></section>`)

  const log = page('/updates/', {
    title: 'บันทึกการพัฒนา | Statecraft 2000',
    text: 'สิ่งที่เพิ่มเข้ามาในเกมแต่ละวัน',
    kind: 'light',
  }, `<div class="lead"><h1>บันทึกการพัฒนา</h1><p>สิ่งที่เพิ่มเข้ามาในเกม เรียงจากวันล่าสุด</p></div><div class="log prose">${updates}</div>`)

  return new Map([
    ['/', home],
    ['/features/', index],
    ...features.map((f, i) => [`/features/${f.slug}/`, detail(f, i)]),
    ['/improve/', improve],
    ['/updates/', log],
  ])
}
