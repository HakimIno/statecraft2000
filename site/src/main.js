const still = matchMedia('(prefers-reduced-motion: reduce)').matches

hours()
gallery()
filter()

/** The hero: a slider blends pictures that one camera took at five hours. */
function hours() {
  const hero = document.querySelector('[data-hours]')
  if (!hero) return
  const stops = JSON.parse(hero.dataset.hours)
  const pictures = [...hero.querySelectorAll('.sky img')]
  const slider = hero.querySelector('input')
  const [time, name] = [hero.querySelector('output'), hero.querySelector('.now span')]
  const buttons = [...hero.querySelectorAll('[data-stop]')]
  let run = 0

  const show = (value) => {
    const below = Math.min(Math.floor(value), stops.length - 2)
    const part = value - below
    pictures.forEach((picture, i) => {
      picture.hidden = i !== below && i !== below + 1
      picture.style.opacity = i === below + 1 ? part : 1
    })
    const minutes = Math.round((stops[below].at + (stops[below + 1].at - stops[below].at) * part) * 60)
    time.value = `${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`
    const near = Math.round(value)
    name.textContent = stops[near].name
    buttons.forEach((button, i) => button.classList.toggle('on', i === near))
    slider.value = value
    slider.setAttribute('aria-valuetext', `${time.value} ${stops[near].name}`)
  }

  const glide = (to, length) => {
    cancelAnimationFrame(run)
    if (still) return show(to)
    const from = Number(slider.value)
    const began = performance.now()
    const step = (now) => {
      const t = Math.min((now - began) / length, 1)
      show(from + (to - from) * (t * t * (3 - 2 * t)))
      if (t < 1) run = requestAnimationFrame(step)
    }
    run = requestAnimationFrame(step)
  }

  slider.addEventListener('input', () => {
    cancelAnimationFrame(run)
    show(Number(slider.value))
  })
  buttons.forEach((button, i) => button.addEventListener('click', () => glide(i, 900)))

  // The night picture comes with the page. The others follow, then the slider appears.
  const base = import.meta.env.BASE_URL
  const wait = pictures.map((picture, i) => {
    if (picture.src) return picture.decode()
    picture.sizes = '100vw'
    picture.srcset = `${base}img/hour-${i}-s.webp 960w, ${base}img/hour-${i}.webp 2560w`
    picture.src = `${base}img/hour-${i}.webp`
    return picture.decode()
  })
  Promise.all(wait).then(
    () => {
      hero.querySelector('.hours').hidden = false
      if (still) return show(3)
      // Once, on arrival: the sun goes down and the town turns its lights on.
      show(2)
      glide(3, 3200)
    },
    () => {}, // Without all pictures the night stays.
  )
}

function gallery() {
  const list = document.querySelector('.gallery ul')
  if (!list) return
  const turn = document.querySelector('.turn')
  turn.hidden = false
  turn.addEventListener('click', ({ target }) => {
    const way = Number(target.dataset?.turn)
    if (way) list.scrollBy({ left: way * list.firstElementChild.offsetWidth, behavior: still ? 'auto' : 'smooth' })
  })
}

/** The points to improve, by level and system. The address keeps the choice. */
function filter() {
  const form = document.querySelector('.filter')
  if (!form) return
  form.hidden = false
  const points = [...document.querySelectorAll('.points > li')]
  const asked = new URLSearchParams(location.search)
  for (const key of ['level', 'system']) {
    const field = form.elements[key]
    field.value = asked.get(key) ?? ''
    // An unknown choice in the address counts as none.
    if (field.value !== (asked.get(key) ?? '')) field.value = ''
  }
  const apply = () => {
    const wanted = Object.fromEntries(['level', 'system'].map((key) => [key, form.elements[key].value]))
    let shown = 0
    for (const point of points) {
      point.hidden = Object.entries(wanted).some(([key, value]) => value && point.dataset[key] !== value)
      if (!point.hidden) shown += 1
    }
    form.querySelector('[role=status]').textContent = `${shown} จุด`
    document.querySelector('.none').hidden = shown > 0
    const query = new URLSearchParams(Object.entries(wanted).filter(([, value]) => value)).toString()
    history.replaceState(null, '', `${location.pathname}${query ? `?${query}` : ''}${location.hash}`)
  }
  form.addEventListener('change', apply)
  apply()
}
