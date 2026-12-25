<script lang="ts">
  import { onMount } from 'svelte'

  /** `parada`: o microfone ainda não abriu. `ouvindo`: as barras seguem a voz. `escrevendo`: uma onda corre por elas. */
  let { level, pace, colors }: { level: number; pace: 'parada' | 'ouvindo' | 'escrevendo'; colors: [string, string] } = $props()
  const COUNT = 13
  const WIDTH = 3
  const GAP = 3
  const W = COUNT * (WIDTH + GAP) - GAP
  const H = 22
  let canvas: HTMLCanvasElement
  let place: HTMLElement

  onMount(() => {
    const still = matchMedia('(prefers-reduced-motion: reduce)')
    const g = canvas.getContext('2d')
    if (!g) return
    let frame = 0
    let last = performance.now()
    let now = 0
    const loop = (at: number) => {
      const seconds = Math.min(0.1, (at - last) / 1000)
      last = at
      // Sobe depressa com a voz e desce devagar, como o brilho.
      now += (level - now) * Math.min(1, seconds * (level > now ? 16 : 6))
      const time = still.matches ? 0 : at / 1000
      const dpr = devicePixelRatio || 1
      const [wide, high] = [Math.round(canvas.clientWidth * dpr), Math.round(canvas.clientHeight * dpr)]
      if (canvas.width !== wide) canvas.width = wide
      if (canvas.height !== high) canvas.height = high
      g.setTransform(dpr, 0, 0, dpr, 0, 0)
      g.clearRect(0, 0, wide, high)
      g.translate(place.offsetLeft, place.offsetTop)
      const ink = g.createLinearGradient(0, 0, W, 0)
      ink.addColorStop(0, colors[0])
      ink.addColorStop(1, colors[1])
      g.fillStyle = ink
      g.globalAlpha = pace === 'parada' ? 0.35 : 1
      for (let i = 0; i < COUNT; i++) {
        const middle = 1 - Math.abs(i - (COUNT - 1) / 2) / COUNT
        const dance = 0.55 + 0.45 * Math.sin(time * (7 + ((i * 5) % 4)) + i * 1.9)
        const run = Math.max(0, Math.cos(time * 5 - i * 0.55)) ** 3
        const size = pace === 'ouvindo' ? now * middle * dance : pace === 'escrevendo' ? 0.55 * run : 0
        const tall = WIDTH + (H - WIDTH) * size
        g.beginPath()
        g.roundRect(i * (WIDTH + GAP), (H - tall) / 2, WIDTH, tall, WIDTH / 2)
        g.fill()
      }
      frame = requestAnimationFrame(loop)
    }
    frame = requestAnimationFrame(loop)
    return () => cancelAnimationFrame(frame)
  })
</script>

<!-- O desenho cobre a cápsula toda: sem o DMA-BUF, o WebKitGTK transparente só guarda na tela o
     trecho redesenhado por último, e o fundo dela sumiria. -->
<span bind:this={place} style:width="{W}px" style:height="{H}px"></span>
<canvas bind:this={canvas} aria-hidden="true"></canvas>

<style>
  span { flex: none; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; pointer-events: none; }
</style>
