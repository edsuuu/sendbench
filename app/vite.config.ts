import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

export default defineConfig(({ mode }) => ({
  plugins: [svelte()],
  resolve: mode === 'test' ? { conditions: ['browser'] } : {},
  clearScreen: false,
  server: { host: '127.0.0.1', port: 4139, strictPort: true },
  build: { target: 'safari16' },
  test: { environment: 'jsdom', css: { include: [/\.css\?raw/] } },
}));
