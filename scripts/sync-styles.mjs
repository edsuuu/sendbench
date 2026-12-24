// Copia os estilos do app para a página e atualiza os ícones embutidos nos dois HTML.
// Rode depois de mexer em app/src/styles ou app/src/icons: node scripts/sync-styles.mjs
import { copyFileSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';

const root = new URL('../', import.meta.url);
const path = (relative) => new URL(relative, root);

for (const file of ['styles/tokens.css', 'styles/base.css', 'fonts/recursive-mono.woff2']) copyFileSync(path(`app/src/${file}`), path(`site/${file}`));

const symbols = readdirSync(path('app/src/icons')).filter((file) => file.endsWith('.svg')).sort().map((file) => {
  const drawing = readFileSync(path(`app/src/icons/${file}`), 'utf8').trim().replace(/^<svg[^>]*>|<\/svg>$/g, '');
  return { name: file.slice(0, -4), html: `<symbol id="i-${file.slice(0, -4)}" viewBox="0 0 16 16">${drawing}</symbol>` };
});

const demo = readFileSync(path('site/demo.js'), 'utf8');
for (const [page, all] of [['design/design-system.html', true], ['site/index.html', false]]) {
  const html = readFileSync(path(page), 'utf8');
  const wanted = symbols.filter(({ name }) => all || html.includes(`href="#i-${name}"`) || demo.includes(`#icon('${name}')`));
  const sprite = `<!-- icones --><svg hidden>${wanted.map((symbol) => symbol.html).join('')}</svg><!-- /icones -->`;
  writeFileSync(path(page), html.replace(/<!-- icones -->(.*?<!-- \/icones -->)?/s, () => sprite));
}
