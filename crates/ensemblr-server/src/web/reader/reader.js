// Opens a Published copy in the browser (ADR 0098).
//
// The Machine encrypted the copy with AES-256-GCM. Its key is the 43
// characters after the # in the address, which a browser never sends. This
// script fetches the ciphertext from `<page path>/document` and `/files/<n>`,
// decrypts it here and shows it. Every part is sealed for its copy and its
// place in it (the associated data names the copy's id, and the page or the
// file's number), so the server can't swap files or move parts between
// copies. Nothing in the copy is run: its HTML goes in through a <template>,
// scripts, event handlers, styles and ids are dropped, and only pictures and
// plain text open in the browser; everything else downloads.
(function () {
  'use strict'

  const NONCE = 12
  const TAG = 16
  const PICTURES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp']
  const OPENS = [...PICTURES, 'text/plain'] // the only types shown in a tab
  const IN_IMG = [...PICTURES, 'image/svg+xml'] // SVG is safe in <img> only
  const DROPPED = 'script,style,link,meta,base,iframe,frame,object,embed,form,svg,math'
  const BLOB_LIFE = 60000
  const AAD_LABEL = 'concierge published v1'
  // The classes the copy's renderer writes, and the only ones a copy keeps:
  // the page's own styles name others (`state`, `loading`, `notice`...), and a
  // copy must not borrow the look of the server's messages.
  const CLASSES = new Set([
    'agent', 'agent-group', 'agent-steps', 'failure', 'file', 'lines', 'missing',
    'outputs', 'prose', 'questions', 'quiet', 'tool', 'turn', 'user', 'work',
  ])
  const DATA = ['data-file', 'data-download', 'data-svg']
  // The rest of what a copy's HTML carries: what the renderer and the Markdown in a copy write.
  const KEPT = ['alt', 'title', 'align', 'start', 'open', 'type', 'disabled', 'checked']

  const STATES = {
    loading: ['Opening this copy…', 'Your browser is decrypting it. The key never leaves this page.'],
    nokey: ['This address has no key', 'The key is the part after the #, and this address stops before it. Ask for the full address again.'],
    badaddress: ["The key in this address doesn't look right", 'It should be 43 letters, digits, dashes and underscores after the #. Part of it may have been cut off. Try the full address again.'],
    badkey: ["This key doesn't open the copy", 'Check that the whole address was copied, including everything after the #.'],
    gone: ["This copy isn't here any more", "It was unpublished, or the Task it came from was removed from the server. Ask whoever sent it if there's a newer link."],
    denied: ["This server won't send you the copy", 'It may only be open to some people. Reload the page to sign in.'],
    offline: ["Can't reach the server", 'Check your connection, then try again.', true],
    server: ['The server had a problem', "It couldn't send the copy just now. Try again in a minute.", true],
    unreadable: ["This copy can't be shown", "It was made in a format this page doesn't know."],
    nocrypto: ["This browser can't open the copy", 'Decrypting needs a secure connection (https) and a current browser.'],
    broken: ['Something went wrong', "The copy couldn't be opened. Try again.", true],
  }

  class ReaderError extends Error {
    constructor(state) {
      super(state)
      this.state = state
    }
  }

  const main = document.getElementById('reader')
  const notice = document.getElementById('notice')
  // The server serves the page at /p/<id> with no trailing slash, so a
  // relative URL would land beside it, not under it.
  const base = location.pathname.replace(/\/+$/, '')
  const copyId = base.split('/').pop()
  let key = null
  let files = new Map()
  let noticeTimer = 0

  // `concierge published v1` ‖ the copy's id ‖ `document`, or ‖ `file` ‖ the
  // file's number as four bytes, big-endian.
  function aadFor(part, number) {
    const text = new TextEncoder().encode(AAD_LABEL + copyId + part)
    if (number === undefined) return text
    const bytes = new Uint8Array(text.length + 4)
    bytes.set(text)
    new DataView(bytes.buffer).setUint32(text.length, number)
    return bytes
  }

  function show(name) {
    const [heading, text, retry] = STATES[name] || STATES.broken
    const box = document.createElement('section')
    box.className = 'state ' + name
    const h = document.createElement('h1')
    h.textContent = heading
    const p = document.createElement('p')
    p.textContent = text
    box.append(h, p)
    if (retry) {
      const button = document.createElement('button')
      button.textContent = 'Try again'
      button.addEventListener('click', open)
      box.append(button)
    }
    main.setAttribute('aria-busy', String(name === 'loading'))
    main.replaceChildren(box)
  }

  function say(text) {
    clearTimeout(noticeTimer)
    notice.textContent = text
    notice.hidden = false
    noticeTimer = setTimeout(() => (notice.hidden = true), 8000)
  }
  notice.addEventListener('click', () => (notice.hidden = true))

  async function importKey() {
    const text = location.hash.slice(1)
    if (!text) throw new ReaderError('nokey')
    if (!/^[A-Za-z0-9_-]{43}$/.test(text)) throw new ReaderError('badaddress')
    if (!window.crypto || !crypto.subtle) throw new ReaderError('nocrypto')
    const raw = atob(text.replace(/-/g, '+').replace(/_/g, '/') + '=')
    return crypto.subtle.importKey('raw', Uint8Array.from(raw, (c) => c.charCodeAt(0)), 'AES-GCM', false, ['decrypt'])
  }

  async function fetchBytes(path) {
    let response
    try {
      response = await fetch(base + path, { cache: 'no-store', credentials: 'same-origin', referrerPolicy: 'no-referrer' })
      if (response.ok) return new Uint8Array(await response.arrayBuffer())
    } catch {
      throw new ReaderError('offline')
    }
    if (response.status === 404 || response.status === 410) throw new ReaderError('gone')
    if (response.status === 401 || response.status === 403) throw new ReaderError('denied')
    throw new ReaderError('server')
  }

  // 12-byte nonce, then ciphertext and a 16-byte tag, with `aad` as the
  // additional data.
  async function decrypt(bytes, aad) {
    if (bytes.length < NONCE + TAG) throw new ReaderError('badkey')
    try {
      const iv = bytes.subarray(0, NONCE)
      return new Uint8Array(await crypto.subtle.decrypt({ name: 'AES-GCM', iv, additionalData: aad }, key, bytes.subarray(NONCE)))
    } catch {
      throw new ReaderError('badkey')
    }
  }

  function parse(bytes) {
    let copy
    try {
      copy = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes))
    } catch {
      throw new ReaderError('unreadable')
    }
    if (!copy || copy.version !== 1 || typeof copy.body !== 'string') throw new ReaderError('unreadable')
    return copy
  }

  // Defence in depth. The page's policy already runs nothing from the copy.
  // A copy keeps no `style` and no `id`, so it can't cover the page or take
  // the look of a message of the server's, and only the classes its renderer
  // writes and the three data attributes the reader uses.
  function clean(root) {
    root.querySelectorAll(DROPPED).forEach((node) => node.remove())
    for (const node of root.querySelectorAll('*')) {
      for (const { name } of [...node.attributes]) {
        const lower = name.toLowerCase()
        if (lower === 'class') {
          const kept = node.className.split(/\s+/).filter((c) => CLASSES.has(c))
          if (kept.length) node.className = kept.join(' ')
          else node.removeAttribute(name)
        } else if (lower.startsWith('data-')) {
          if (!DATA.includes(lower)) node.removeAttribute(name)
        } else if (lower === 'href') {
          // Handled below.
        } else if (!KEPT.includes(lower)) {
          node.removeAttribute(name)
        }
      }
      const href = node.getAttribute('href')
      if (href !== null && !/^(https?:|mailto:)/i.test(href.trim())) node.removeAttribute('href')
      if (node.localName === 'a' && node.hasAttribute('href')) {
        node.target = '_blank'
        node.rel = 'noopener noreferrer'
      }
    }
  }

  function type(file) {
    return String((file && file.type) || '').split(';')[0].trim().toLowerCase()
  }

  function fileName(file) {
    // No path separators, control or direction-override characters.
    const name = String((file && file.name) || '').replace(/[\u0000-\u001f\u007f/\\‪-‮⁦-⁩]+/g, '_').trim()
    return name || 'file'
  }

  function blobUrl(bytes, mime) {
    const url = URL.createObjectURL(new Blob([bytes], { type: mime }))
    setTimeout(() => URL.revokeObjectURL(url), BLOB_LIFE) // long enough for a tab or a download to take it
    return url
  }

  function fileOf(node) {
    return /^\d+$/.test(node.dataset.file) ? files.get(Number(node.dataset.file)) : undefined
  }

  async function fileBytes(file) {
    return decrypt(await fetchBytes('/files/' + file.number), aadFor('file', file.number))
  }

  function leaveOut(img) {
    const span = document.createElement('span')
    span.className = 'missing'
    span.textContent = (img.alt || 'A picture') + " isn't available"
    img.replaceWith(span)
  }

  /**
   * Shows `blob` in `img` from an object URL that lasts until it loads, or
   * says the picture is missing when it doesn't.
   *
   * @param {HTMLImageElement} img - The copy's picture.
   * @param {Blob} blob - Its bytes, typed.
   * @returns {void}
   */
  function showPicture(img, blob) {
    const url = URL.createObjectURL(blob)
    img.addEventListener('load', () => URL.revokeObjectURL(url), { once: true })
    img.addEventListener('error', () => {
      URL.revokeObjectURL(url)
      leaveOut(img)
    }, { once: true })
    img.src = url
  }

  /**
   * Decrypts the file `img` names and shows it, when it is a picture.
   *
   * @param {HTMLImageElement} img - A picture of the copy.
   * @returns {Promise<void>} Settles once the picture is shown or left out.
   */
  async function loadPicture(img) {
    const file = fileOf(img)
    try {
      if (!file || !IN_IMG.includes(type(file))) throw new Error('not a picture')
      showPicture(img, new Blob([await fileBytes(file)], { type: type(file) }))
    } catch {
      leaveOut(img)
    }
  }

  /**
   * Shows a chart the copy's renderer drew (ADR 0132) as a picture: an SVG
   * in an <img> runs no script and loads nothing.
   *
   * @param {HTMLImageElement} img - The chart's picture, its SVG in `data-svg`.
   * @returns {void}
   */
  function drawChart(img) {
    const svg = new Blob([img.dataset.svg], { type: 'image/svg+xml' })
    img.removeAttribute('data-svg')
    showPicture(img, svg)
  }

  async function openFile(link) {
    const file = fileOf(link)
    if (!file) return say("That file isn't part of this copy.")
    const mime = type(file)
    const name = fileName(file)
    // The tab opens now, inside the click, so a popup blocker lets it through.
    const tab = !link.hasAttribute('data-download') && OPENS.includes(mime) ? window.open('', '_blank') : null
    if (tab) tab.opener = null
    try {
      const bytes = await fileBytes(file)
      if (tab) {
        tab.location.replace(blobUrl(bytes, mime === 'text/plain' ? 'text/plain;charset=utf-8' : mime))
        return
      }
      // A download never gets its own type, so nothing renders if it is opened.
      const a = document.createElement('a')
      a.href = blobUrl(bytes, 'application/octet-stream')
      a.download = name
      document.body.append(a)
      a.click()
      a.remove()
    } catch (error) {
      if (tab) tab.close()
      const state = error instanceof ReaderError ? error.state : ''
      say(
        state === 'gone' ? name + ' is no longer on the server.'
          : state === 'offline' ? "Can't reach the server to get " + name + '.'
          : "Couldn't open " + name + '.',
      )
    }
  }

  main.addEventListener('click', (event) => {
    const link = event.target instanceof Element && event.target.closest('a[data-file]')
    if (!link || event.button || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
    event.preventDefault()
    openFile(link)
  })

  async function worker(jobs) {
    for (let job = jobs.shift(); job; job = jobs.shift()) await job()
  }

  function render(copy) {
    files = new Map((Array.isArray(copy.files) ? copy.files : []).filter((f) => f && Number.isInteger(f.number) && f.number >= 0 && f.number < 2 ** 32).map((f) => [f.number, f]))
    document.title = (String(copy.title || '').trim() || 'Untitled Task') + ' · Concierge'
    const template = document.createElement('template')
    template.innerHTML = copy.body
    clean(template.content)
    for (const link of template.content.querySelectorAll('a[data-file]')) link.href = location.href // keeps it a real link
    main.setAttribute('aria-busy', 'false')
    main.replaceChildren(template.content)
    main.querySelectorAll('img[data-svg]').forEach(drawChart)
    const jobs = [...main.querySelectorAll('img[data-file]')].map((img) => () => loadPicture(img))
    for (let i = 0; i < 4; i++) worker(jobs)
  }

  /**
   * Fetches the copy, decrypts it with the key in the address and shows it,
   * or says why not. A change of fragment, all that a full address pasted
   * into the same tab changes, reloads the page, so an attempt still running
   * can't reach the next one's key or screen.
   *
   * @returns {Promise<void>} Settles once the page shows the outcome.
   */
  async function open() {
    show('loading')
    try {
      key = await importKey()
      render(parse(await decrypt(await fetchBytes('/document'), aadFor('document'))))
    } catch (error) {
      show(error instanceof ReaderError ? error.state : 'broken')
    }
  }

  addEventListener('hashchange', () => location.reload())
  open()
})()
