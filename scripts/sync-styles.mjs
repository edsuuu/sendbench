// Copia os estilos do app para a página, monta a página com a coleção dela e atualiza os ícones embutidos nos dois HTML.
// Rode depois de mexer em app/src/styles, app/src/icons ou site/collection: node scripts/sync-styles.mjs
import { copyFileSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { RequestFile } from '../site/client/RequestFile.js';

const root = new URL('../', import.meta.url);
const path = (relative) => new URL(relative, root);
const read = (relative) => readFileSync(path(relative), 'utf8');

for (const file of ['styles/tokens.css', 'styles/base.css', 'fonts/recursive-mono.woff2']) copyFileSync(path(`app/src/${file}`), path(`site/${file}`));

const routes = readdirSync(path('site/collection/page'))
  .filter((name) => name !== 'folder.yaml')
  .map((name) => new RequestFile(read(`site/collection/page/${name}`)))
  .sort((first, second) => first.seq - second.seq)
  .map((file) => ({ file, id: file.url.split('/').at(-1) }));
for (const { file, id } of routes) writeFileSync(path(`site/${id}.html`), file.example);

const tree = routes.map(({ file, id }) => `<li><a class="tree-row" style="--depth:1" href="#${id}"><span class="method" data-method="${file.method}">${file.method}</span><span class="tree-name">${file.name}</span></a></li>`);
const sections = routes.map(({ file, id }) => `<section class="panes exchange" id="${id}" aria-label="${file.name}">
<div class="pane request" role="group" aria-label="Request">
<form class="pane-head url-head" action="${id}"><div class="url-bar"><span class="select"><span class="method" data-method="${file.method}">${file.method}</span></span><span class="var-input"><span class="var-view">${RequestFile.variables(file.url, ['site'])}</span></span><button class="btn" data-kind="primary">Enviar</button></div></form>
<div class="pane-body"><pre class="code" data-file tabindex="0" aria-label="Arquivo da request">${file.html()}</pre></div>
</div>
<div class="rule"></div>
<div class="pane response" role="group" aria-label="Resposta">
<div class="pane-head"><p class="response-summary" role="status"><span class="status">Exemplo salvo no arquivo</span></p></div>
<div class="pane-body"><article class="answer">${file.page}</article></div>
</div>
</section>`);

const put = (html, name, content) => html.replace(new RegExp(`<!-- ${name} -->(.*?<!-- /${name} -->)?`, 's'), () => `<!-- ${name} -->${content}<!-- /${name} -->`);
writeFileSync(path('site/index.html'), put(put(read('site/index.html'), 'tree', tree.join('')), 'collection', `\n${sections.join('\n')}\n`));

const symbols = readdirSync(path('app/src/icons')).filter((file) => file.endsWith('.svg')).sort().map((file) => {
  const drawing = read(`app/src/icons/${file}`).trim().replace(/^<svg[^>]*>|<\/svg>$/g, '');
  return { name: file.slice(0, -4), html: `<symbol id="i-${file.slice(0, -4)}" viewBox="0 0 16 16">${drawing}</symbol>` };
});

const client = readdirSync(path('site/client')).map((file) => read(`site/client/${file}`)).join('');
for (const [page, all] of [['design/design-system.html', true], ['site/index.html', false]]) {
  const html = read(page);
  const wanted = symbols.filter(({ name }) => all || html.includes(`href="#i-${name}"`) || new RegExp(`icon\\([^)]*'${name}'`).test(client));
  writeFileSync(path(page), put(html, 'icones', `<svg hidden>${wanted.map((symbol) => symbol.html).join('')}</svg>`));
}
