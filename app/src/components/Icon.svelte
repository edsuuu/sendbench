<script lang="ts" module>
  const files = import.meta.glob<string>('../icons/*.svg', { query: '?raw', import: 'default', eager: true });
</script>

<script lang="ts">
  let { name, extra = '' }: { name: string; extra?: string } = $props();
  const drawing = $derived(files[`../icons/${name}.svg`]!.replace('<svg', `<svg class="icon ${extra}" aria-hidden="true"`));
</script>

{@html drawing}
