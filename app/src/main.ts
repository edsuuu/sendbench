import { mount } from 'svelte';
import App from './App.svelte';
import { Backend } from './lib/Backend';
import { WorkspaceState } from './lib/WorkspaceState.svelte';
import './styles/tokens.css';
import './styles/base.css';

const workspace = new WorkspaceState(new Backend());
mount(App, { target: document.getElementById('app')!, props: { workspace } });

if ('__SENDBENCH_MEASURE__' in window) {
  import('./lib/Measure').then(({ Measure }) => new Measure(workspace).run());
}
