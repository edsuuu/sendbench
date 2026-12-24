import { mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from '@playwright/test';

// No macOS o Firefox precisa criar a pasta dele em ~/Library; dentro de node_modules o npm ci não conseguiria apagá-la.
const firefoxHome = fileURLToPath(new URL('.firefox', import.meta.url));
mkdirSync(firefoxHome, { recursive: true });

const preview = 'npx vite preview --host 127.0.0.1 --strictPort --bypass-lock';

export default defineConfig({
  testDir: 'src',
  testMatch: '*.e2e.ts',
  outputDir: 'test-results',
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  workers: 2,
  timeout: 180_000,
  reporter: 'list',
  // SCREENSHOTS=<pasta absoluta> grava um print de cada tela, só no Chromium.
  metadata: { screenshots: process.env.SCREENSHOTS },
  use: { actionTimeout: 10_000, locale: 'pt-BR', timezoneId: 'America/Sao_Paulo' },
  webServer: [
    // O mesmo caminho do GitHub Pages: link que começa na raiz quebra aqui também.
    { command: `${preview} --port 4730 --outDir ../site --base /sendbench/`, url: 'http://127.0.0.1:4730/sendbench/' },
    { command: `${preview} --port 4731`, url: 'http://127.0.0.1:4731/' },
  ],
  projects: [
    { name: 'chromium', use: { browserName: 'chromium' } },
    { name: 'firefox', use: { browserName: 'firefox', launchOptions: { env: { ...process.env, CFFIXED_USER_HOME: firefoxHome } as Record<string, string> } } },
    // O Safari do Mac só leva o Tab a links e botões junto com Option.
    { name: 'webkit', use: { browserName: 'webkit' }, metadata: { tabKey: process.platform === 'darwin' ? 'Alt+Tab' : 'Tab' } },
  ],
});
