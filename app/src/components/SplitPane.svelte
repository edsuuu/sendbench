<script lang="ts">
  import { onMount } from 'svelte';

  interface Props {
    label: string;
    name: string;
    min: number;
    max: number;
    reserve: number;
    initial?: number;
  }

  const STEP = 16;
  let { label, name, min, max, reserve, initial }: Props = $props();
  let handle: HTMLDivElement;
  let width = $state<number | null>(null);
  let dragging = $state(false);

  const storageKey = $derived(`requisita.largura.${name}`);
  const steps: Record<string, number> = { ArrowLeft: -STEP, ArrowRight: STEP, Home: -Infinity, End: Infinity };

  onMount(() => {
    const stored = Number(localStorage.getItem(storageKey));
    if (stored >= min && stored <= max) apply(stored);
    else width = initial ?? measured();
  });

  function measured(): number {
    return (handle.previousElementSibling as HTMLElement).offsetWidth;
  }

  function apply(value: number): void {
    width = value;
    handle.parentElement!.style.setProperty(`--${name}-width`, `${value}px`);
  }

  function resize(target: number): void {
    const available = handle.parentElement!.offsetWidth - reserve;
    apply(Math.round(Math.max(min, Math.min(max, available, target))));
    localStorage.setItem(storageKey, String(width));
  }

  function onkeydown(event: KeyboardEvent): void {
    const step = steps[event.key];
    if (step === undefined) return;
    event.preventDefault();
    resize(measured() + step);
  }

  function onpointerdown(event: PointerEvent): void {
    handle.setPointerCapture(event.pointerId);
    dragging = true;
  }

  function onpointermove(event: PointerEvent): void {
    if (dragging) resize(event.clientX - handle.parentElement!.getBoundingClientRect().left);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="splitter"
  bind:this={handle}
  role="separator"
  aria-orientation="vertical"
  aria-label={label}
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuenow={width}
  tabindex="0"
  data-dragging={dragging || undefined}
  {onkeydown}
  {onpointerdown}
  {onpointermove}
  onlostpointercapture={() => (dragging = false)}
></div>
