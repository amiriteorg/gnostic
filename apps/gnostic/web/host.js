// The few things only the page can do.
export function save(name, text) {
  const link = document.createElement('a')
  link.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }))
  link.download = name
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000)
}

export function open(done) {
  const input = document.createElement('input')
  input.type = 'file'
  input.accept = '.json,application/json'
  input.onchange = async () => input.files[0] && done(await input.files[0].text())
  input.click()
}

export function onDrop(done) {
  addEventListener('dragover', (e) => e.preventDefault())
  addEventListener('drop', async (e) => {
    e.preventDefault()
    if (e.dataTransfer?.files[0]) done(await e.dataTransfer.files[0].text())
  })
}

// The picture is a canvas, so its content is repeated here in words for screen readers.
export function announce(text) {
  document.getElementById('reader').textContent = text
}

export function ready() {
  document.getElementById('message').hidden = true
  document.getElementById('view').focus()
}

export function fail(text) {
  const box = document.getElementById('message')
  box.hidden = false
  box.textContent = text
}

export function prefersStill() {
  return matchMedia('(prefers-reduced-motion: reduce)').matches
}

// `?gpu=webgl` skips WebGPU, to check the fallback in a browser that has both.
export function forcesWebgl() {
  return new URLSearchParams(location.search).get('gpu') === 'webgl'
}
