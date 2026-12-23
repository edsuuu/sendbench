<script lang="ts">
  import type { TestResult } from '../lib/ipc';
  import Icon from './Icon.svelte';

  let { tests }: { tests: TestResult[] } = $props();
</script>

<ul class="results">
  {#each tests as test, index (index)}
    <li data-result={test.passed ? 'pass' : 'fail'}>
      <Icon name={test.passed ? 'pass' : 'fail'} />
      <span>{test.name}</span>
      <span class="metric">{test.passed ? 'passou' : 'falhou'}</span>
      {#if test.message}<p class="detail">{test.message}</p>{/if}
    </li>
  {/each}
</ul>
