<script lang="ts">
  import { onMount } from 'svelte'
  import { Ink } from '../lib/tinta'

  let { level, active = true }: { level: number; active?: boolean } = $props()
  let canvas: HTMLCanvasElement
  let ink = $state.raw<Ink>()

  onMount(() => {
    ink = new Ink(canvas)
    return () => ink?.stop()
  })
  $effect(() => {
    if (ink) ink.level = level
  })
  $effect(() => {
    if (active) ink?.start()
    else ink?.stop()
  })
</script>

<canvas bind:this={canvas} class={{ parada: !active }} aria-hidden="true"></canvas>

<style>
  canvas { display: block; width: 100%; height: 100%; min-width: 0; mask-image: linear-gradient(90deg, #0000, #000 2.5rem); }
  .parada { opacity: 0.45; }
</style>
