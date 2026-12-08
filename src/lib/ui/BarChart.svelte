<script lang="ts">
  export interface Bar { label: string; value: number; detail?: string }
  let { data, format = (value: number) => String(value), height = 220, label, tickEvery = 0, unit = 1, tooltip }: {
    data: Bar[]; format?: (value: number) => string; height?: number; label: string; tickEvery?: number; unit?: number; tooltip?: (value: number) => string;
  } = $props();
  let width = $state(600);
  let hovered = $state<number | null>(null);
  const pad = { top: 12, right: 8, bottom: 26, left: 64 };
  function niceStep(value: number) {
    if (value <= 0) return 1;
    const raw = value / 4;
    const power = 10 ** Math.floor(Math.log10(raw));
    for (const step of [1, 2, 2.5, 5, 10]) if (step * power >= raw) return step * power;
    return 10 * power;
  }
  const max = $derived(niceStep(Math.max(0, ...data.map(item => item.value)) / unit) * 4 * unit);
  const plotWidth = $derived(Math.max(10, width - pad.left - pad.right));
  const plotHeight = $derived(height - pad.top - pad.bottom);
  const slot = $derived(data.length ? plotWidth / data.length : plotWidth);
  const barWidth = $derived(Math.max(2, Math.min(36, slot - 2)));
  const every = $derived(tickEvery || Math.max(1, Math.ceil(data.length / Math.max(1, Math.floor(plotWidth / 56)))));
  const ticks = $derived([0, .25, .5, .75, 1].map(ratio => ({ value: max * ratio, y: pad.top + plotHeight * (1 - ratio) })));
  function bar(index: number, value: number) {
    const h = Math.max(0, (Math.max(0, value) / max) * plotHeight);
    const x = pad.left + index * slot + (slot - barWidth) / 2;
    const y = pad.top + plotHeight - h;
    const r = Math.min(4, barWidth / 2, h);
    if (h <= 0) return '';
    return `M${x},${pad.top + plotHeight} V${y + r} Q${x},${y} ${x + r},${y} H${x + barWidth - r} Q${x + barWidth},${y} ${x + barWidth},${y + r} V${pad.top + plotHeight} Z`;
  }
  const tip = $derived(hovered === null ? null : { item: data[hovered], x: pad.left + hovered * slot + slot / 2 });
</script>

<div class="chart" bind:clientWidth={width} style:height="{height}px">
  <svg {width} {height} role="img" aria-label={label}>
    {#each ticks as tick}
      <line class="grid" x1={pad.left} x2={pad.left + plotWidth} y1={tick.y} y2={tick.y} />
      <text class="axis" x={pad.left - 8} y={tick.y} text-anchor="end" dominant-baseline="middle">{format(tick.value)}</text>
    {/each}
    {#each data as item, index}
      {#if item.value > 0}<path class="bar" class:dim={hovered !== null && hovered !== index} d={bar(index, item.value)} />{/if}
      {#if index % every === 0}<text class="axis" x={pad.left + index * slot + slot / 2} y={height - 8} text-anchor="middle">{item.label}</text>{/if}
      <rect class="hit" x={pad.left + index * slot} y={pad.top} width={slot} height={plotHeight} role="presentation" onpointerenter={() => hovered = index} onpointerleave={() => hovered = null} />
    {/each}
  </svg>
  {#if tip}
    <div class="tooltip" style:left="{Math.min(Math.max(tip.x, 70), width - 70)}px"><strong>{tip.item.detail ?? tip.item.label}</strong><span>{(tooltip ?? format)(tip.item.value)}</span></div>
  {/if}
  <table class="sr-only"><caption>{label}</caption><tbody>{#each data as item}<tr><th scope="row">{item.detail ?? item.label}</th><td>{(tooltip ?? format)(item.value)}</td></tr>{/each}</tbody></table>
</div>

<style>
  .chart { position: relative; width: 100%; }
  svg { display: block; overflow: visible; }
  .grid { stroke: var(--border); stroke-width: 1; }
  .axis { fill: var(--muted); font-size: 11px; font-variant-numeric: tabular-nums; }
  .bar { fill: var(--primary); transition: opacity .15s; }
  .bar.dim { opacity: .45; }
  .hit { fill: transparent; cursor: default; }
  .tooltip { position: absolute; top: 0; transform: translateX(-50%); display: grid; gap: .1rem; padding: .4rem .6rem; border-radius: var(--radius); background: var(--surface); border: 1px solid var(--border); box-shadow: var(--shadow); font-size: .8rem; pointer-events: none; white-space: nowrap; z-index: 2; }
  .tooltip span { font-variant-numeric: tabular-nums; color: var(--muted); }
  .sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
</style>
