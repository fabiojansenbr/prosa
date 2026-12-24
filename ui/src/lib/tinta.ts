const STEP = 1.5 // px que o papel anda por amostra
const RATE = 60 // amostras por segundo
const TURN = 0.42 // avanço da mão por amostra, em radianos

/** Linha escrita à mão: o papel anda sob a pena e a voz abre laços sobre a pauta. */
export class Ink {
  level = 0
  #canvas: HTMLCanvasElement
  #amps: number[] = []
  #count = 0
  #frame = 0
  #last = 0
  #still = matchMedia('(prefers-reduced-motion: reduce)')

  constructor(canvas: HTMLCanvasElement) {
    this.#canvas = canvas
  }

  start() {
    this.stop()
    this.#amps = []
    this.#last = performance.now()
    const loop = (now: number) => {
      const steps = Math.min(30, Math.floor(((now - this.#last) * RATE) / 1000))
      if (steps) {
        this.#last = now
        for (let i = 0; i < steps; i++) {
          const prev = this.#amps.at(-1) ?? 0
          this.#amps.push(prev + (this.level - prev) * 0.16)
          this.#count++
        }
        this.#draw()
      }
      this.#frame = requestAnimationFrame(loop)
    }
    this.#frame = requestAnimationFrame(loop)
  }
  stop() {
    cancelAnimationFrame(this.#frame)
  }

  #draw() {
    const c = this.#canvas
    const [w, h, dpr] = [c.clientWidth, c.clientHeight, devicePixelRatio || 1]
    const g = c.getContext('2d')
    if (!g || !w) return
    if (c.width !== Math.round(w * dpr)) c.width = Math.round(w * dpr)
    if (c.height !== Math.round(h * dpr)) c.height = Math.round(h * dpr)
    const css = getComputedStyle(c)
    const color = (name: string) => css.getPropertyValue(name).trim()
    const base = Math.round(h * 0.76) + 0.5
    g.setTransform(dpr, 0, 0, dpr, 0, 0)
    g.clearRect(0, 0, w, h)
    g.lineCap = g.lineJoin = 'round'
    const stroke = (style: string, width: number, path: () => void) => {
      g.strokeStyle = style
      g.lineWidth = width
      g.beginPath()
      path()
      g.stroke()
    }
    stroke(color('--borda'), 1, () => (g.moveTo(0, base), g.lineTo(w, base)))

    if (this.#still.matches) {
      const end = 4 + (w - 8) * (this.#amps.at(-1) ?? 0)
      stroke(color('--tinta'), 4, () => (g.moveTo(4, base), g.lineTo(end, base)))
      return
    }
    const keep = Math.ceil(w / STEP) + 20
    if (this.#amps.length > keep * 2) this.#amps = this.#amps.slice(-keep)
    const pen = Math.min(w - 10, 8 + this.#amps.length * STEP)
    const tall = h * 0.62
    const from = Math.max(0, this.#amps.length - keep)
    let tip = [pen, base]
    stroke(color('--tinta'), 1.7, () => {
      for (let i = from; i < this.#amps.length; i++) {
        const age = this.#amps.length - 1 - i
        const a = this.#amps[i]
        const turn = (this.#count - age) * TURN
        const up = (a * tall * (1 - Math.cos(turn))) / 2
        tip = [pen - age * STEP - a * 13 * Math.sin(turn) + up * 0.35, base - up]
        if (i === from) g.moveTo(tip[0], tip[1])
        else g.lineTo(tip[0], tip[1])
      }
    })
    g.fillStyle = color('--acafrao')
    g.beginPath()
    g.arc(tip[0], tip[1], 3.5, 0, Math.PI * 2)
    g.fill()
  }
}
