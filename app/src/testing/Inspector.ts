interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

interface Piece extends Box {
  owner: Element;
  text?: Text;
  hasEndSpace?: boolean;
  isWhole: boolean;
}

type Color = [number, number, number, number];

export class Inspector {
  problems = new Set<string>();
  colors = new Map<string, Color>();
  brush = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d', { willReadFrequently: true })!;
  scope: Element = document.body;
  lines: Piece[] = [];
  controls: Piece[] = [];

  async run(isReduced: boolean): Promise<string[]> {
    await this.settle(isReduced);
    this.scope = [...document.querySelectorAll('dialog[open], .menu-floating, .suggest')].at(-1) ?? document.body;
    this.checkBoxes();
    this.readTexts();
    this.readControls();
    this.checkOverlap();
    this.checkCover();
    this.checkContrast();
    return [...this.problems];
  }

  async settle(isReduced: boolean): Promise<void> {
    await document.fonts.ready;
    await this.paint();
    for (const animation of document.getAnimations()) {
      if (isReduced) this.problems.add(`motion under prefers-reduced-motion: ${this.name((animation.effect as KeyframeEffect).target!)}`);
      if (animation.effect!.getComputedTiming().endTime === Infinity) animation.cancel();
      else animation.finish();
    }
    for (const image of document.images) {
      image.loading = 'eager';
      await image.decode().catch(() => {});
      if (!image.naturalWidth) this.problems.add(`broken image: ${image.getAttribute('src')}`);
    }
    // A página pode ainda estar rolando até o último clique; medir assim deslocaria todos os textos.
    do {
      scrollTo({ top: 0, left: 0, behavior: 'instant' });
      await this.paint();
    } while (scrollY > 0);
  }

  paint(): Promise<unknown> {
    return new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  }

  name(node: Element): string {
    const label = (node.getAttribute('aria-label') ?? node.textContent ?? '').trim().replace(/\s+/g, ' ').slice(0, 40);
    return `${node.tagName.toLowerCase()}${[...node.classList].map((item) => `.${item}`).join('')} "${label}"`;
  }

  ancestors(node: Element): Element[] {
    const found = [];
    for (let each: Element | null = node; each && each !== document.documentElement; each = each.parentElement) found.push(each);
    return found;
  }

  isShown(node: Element): boolean {
    if (!node.checkVisibility({ visibilityProperty: true, opacityProperty: true })) return false;
    return !this.ancestors(node).some((each) => {
      const { width, height } = each.getBoundingClientRect();
      return width <= 1 && height <= 1 && getComputedStyle(each).overflowX !== 'visible';
    });
  }

  scrolls(value: string): boolean {
    return ['auto', 'scroll'].includes(value);
  }

  hides(value: string): boolean {
    return ['hidden', 'clip'].includes(value);
  }

  isEllipsis(node: Element): boolean {
    return getComputedStyle(node).textOverflow === 'ellipsis';
  }

  // Ponta de até 9 px, a largura do divisor, que sobra na borda de uma lista rolada não é para ler nem clicar.
  isReadable({ left, top, right, bottom }: Box): boolean {
    return right - left > 9 && bottom - top > 5;
  }

  visiblePart(node: Element, box: Box): Box & { isCut: boolean; isScrollable: boolean } {
    let { left, top, right, bottom } = box;
    let isCut = false;
    let isScrollable = false;
    for (const each of this.ancestors(node)) {
      const { overflowX, overflowY } = getComputedStyle(each);
      if (each === document.body || (overflowX === 'visible' && overflowY === 'visible')) continue;
      const edge = each.getBoundingClientRect();
      const isWide = this.hides(overflowX) && (left < edge.left - 1 || right > edge.right + 1);
      const isTall = this.hides(overflowY) && (top < edge.top - 2 || bottom > edge.bottom + 2);
      const { paddingLeft, paddingRight } = getComputedStyle(each);
      const isShort = each.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight) < 24;
      isCut ||= !isScrollable && ((isWide && (!this.isEllipsis(each) || isShort)) || isTall);
      isScrollable ||= this.scrolls(overflowX) || this.scrolls(overflowY);
      [left, top, right, bottom] = [Math.max(left, edge.left), Math.max(top, edge.top), Math.min(right, edge.right), Math.min(bottom, edge.bottom)];
    }
    return { left, top, right, bottom, isCut, isScrollable };
  }

  checkBoxes(): void {
    const { scrollWidth, scrollHeight, clientWidth, clientHeight } = document.documentElement;
    for (const use of this.scope.querySelectorAll('use')) {
      if (this.isShown(use.ownerSVGElement!) && !document.querySelector(use.getAttribute('href')!)) this.problems.add(`missing symbol: ${use.getAttribute('href')}`);
    }
    if (scrollWidth > clientWidth) this.problems.add(`sideways scroll: ${scrollWidth} in ${clientWidth} px`);
    if (document.querySelector('#app') && scrollHeight > clientHeight) this.problems.add(`the whole window scrolls: ${scrollHeight} in ${clientHeight} px`);
    if (this.scope !== document.body) {
      const { left, top, right, bottom } = this.scope.getBoundingClientRect();
      if (left < 0 || top < 0 || right > clientWidth || bottom > clientHeight) this.problems.add(`larger than the screen: ${this.name(this.scope)}`);
    }
    for (const node of this.scope.querySelectorAll('*')) {
      if (node.closest('svg') !== null && node.tagName !== 'svg') continue;
      if (!this.isShown(node)) continue;
      const box = node.getBoundingClientRect();
      const { left, right } = this.visiblePart(node, box);
      if (left < right && (left < -1 || right > clientWidth + 1)) this.problems.add(`off screen: ${this.name(node)}`);
      const { overflowX, overflowY } = getComputedStyle(node);
      if (this.scrolls(overflowY) && node.scrollHeight > node.clientHeight + 1 && node.clientHeight < 48) this.problems.add(`squeezed scroll area, ${node.clientHeight} px: ${this.name(node)}`);
      if (node.matches('dialog, .menu, .shell, .main, .panes, .pane-body') && this.scrolls(overflowX) && node.scrollWidth > node.clientWidth + 1) this.problems.add(`sideways scroll inside ${this.name(node)}`);
    }
  }

  readTexts(): void {
    const walker = document.createTreeWalker(this.scope, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const text = walker.currentNode as Text;
      const owner = text.parentElement!;
      if (!text.data.trim() || owner.closest('select, textarea, title') || !this.isShown(owner)) continue;
      const range = document.createRange();
      range.selectNodeContents(text);
      const rects = [...range.getClientRects()].filter(({ width, height }) => width >= 1 && height >= 1);
      if (rects.length > 1) this.checkWords(text, range);
      const hasEndSpace = rects.length > 1 || /\s$/.test(text.data);
      const holder = this.ancestors(owner).find((each) => !['inline', 'contents'].includes(getComputedStyle(each).display))!;
      const edge = holder.getBoundingClientRect();
      for (const rect of rects) {
        const { isCut, isScrollable, ...part } = this.visiblePart(owner, rect);
        // .var-view espelha o campo, que rola com o cursor enquanto está em edição.
        if (isCut && !owner.closest('.var-view')?.parentElement!.matches(':focus-within')) this.problems.add(`cut text: ${this.name(owner)}`);
        const isLeaking = edge.width > 0 && (rect.left < edge.left - 1 || rect.right > edge.right + 1);
        if (isLeaking && !isScrollable && getComputedStyle(holder).overflowX === 'visible') this.problems.add(`text leaks from its box: ${this.name(owner)}`);
        if (this.isReadable(part)) this.lines.push({ owner, text, hasEndSpace, isWhole: true, ...part });
      }
    }
  }

  checkWords(text: Text, range: Range): void {
    for (const { 0: word, index } of text.data.matchAll(/(?<!\S)[\p{L}\p{N}]{2,20}(?!\S)/gu)) {
      range.setStart(text, index);
      range.setEnd(text, index + word.length);
      const tops = [...range.getClientRects()].filter(({ width }) => width >= 1).map(({ top }) => Math.round(top));
      if (new Set(tops).size > 1) this.problems.add(`broken word: ${word}`);
    }
  }

  readControls(): void {
    const wanted = 'a[href], button, input, select, textarea, summary, video, [role=option], [tabindex="0"]';
    for (const owner of this.scope.querySelectorAll(wanted)) {
      if (!this.isShown(owner)) continue;
      const box = owner.getBoundingClientRect();
      const { isCut, isScrollable, ...part } = this.visiblePart(owner, box);
      if (isCut) this.problems.add(`cut control: ${this.name(owner)}`);
      const isWhole = part.right - part.left > box.width - 1 && part.bottom - part.top > box.height - 1;
      if (isWhole || this.isReadable(part)) this.controls.push({ owner, isWhole, ...part });
    }
  }

  checkOverlap(): void {
    const inked = this.lines
      .map((line) => ({ ...line, top: line.top + (line.bottom - line.top) / 4, bottom: line.bottom - (line.bottom - line.top) / 4 }))
      .sort((first, second) => first.top - second.top);
    inked.forEach((line, position) => {
      for (const other of inked.slice(position + 1)) {
        if (other.top >= line.bottom) break;
        if (other.text !== line.text && other.left < line.right - 1 && line.left < other.right - 1) this.problems.add(`overlapping text: ${this.name(line.owner)} and ${this.name(other.owner)}`);
      }
    });
  }

  checkCover(): void {
    const { clientHeight, scrollHeight } = document.documentElement;
    let pending = [...this.lines, ...this.controls].filter(({ owner, text }) => text || getComputedStyle(owner).pointerEvents !== 'none');
    for (let isEnd = false, offset = 0; !isEnd; offset += clientHeight * 0.8) {
      scrollTo({ top: offset, behavior: 'instant' });
      const moved = scrollY;
      isEnd = moved + 1 < offset || moved + clientHeight >= scrollHeight - 1;
      pending = pending.filter((piece) => {
        // Em trecho de uma letra, o meio pode cair no espaço do fim da linha, que o WebKit mede e não acerta.
        // Sem esse espaço vale o meio: na borda de uma lista rolada, a ponta fica sob os 4 px do divisor.
        const isShort = piece.hasEndSpace && piece.right - piece.left < 16;
        const x = isShort ? piece.left + 3 : (piece.left + piece.right) / 2;
        const y = (piece.top + piece.bottom) / 2 - moved;
        if ((y < 25 && moved > 0) || (y > clientHeight - 25 && !isEnd)) return true;
        this.checkPoint(piece, x, y);
        return false;
      });
    }
    for (const { owner } of pending) this.problems.add(`unreachable by scrolling: ${this.name(owner)}`);
    scrollTo({ top: 0, behavior: 'instant' });
  }

  // Texto que o ponteiro atravessa, como o do campo com variável: o que vale é nada pintado ficar por cima.
  checkPaint(owner: HTMLElement, x: number, y: number): void {
    owner.style.pointerEvents = 'auto';
    const stack = document.elementsFromPoint(x, y);
    owner.style.pointerEvents = '';
    // Fora da pilha o texto nem é pintado: o WebKit tira dela o que as reticências cortaram.
    const above = stack.slice(0, Math.max(stack.indexOf(owner), 0)).find((each) => this.rgba(getComputedStyle(each).backgroundColor)[3] > 0.5);
    if (above) this.problems.add(`covered: ${this.name(owner)} by ${this.name(above)}`);
  }

  checkPoint({ owner, text, isWhole }: Piece, x: number, y: number): void {
    if (getComputedStyle(owner).pointerEvents === 'none') {
      this.checkPaint(owner as HTMLElement, x, y);
      return;
    }
    const target = owner.closest('label') ?? owner;
    const hits = (left: number, top: number) => target.contains(document.elementFromPoint(left, top));
    if (!hits(x, y)) {
      const above = document.elementFromPoint(x, y);
      this.problems.add(`covered: ${this.name(owner)} by ${above ? this.name(above) : 'nothing'}`);
      return;
    }
    // O divisor tem 9 px para não roubar o clique dos vizinhos; as setas do teclado fazem o mesmo.
    if (text || !isWhole || owner.matches('[role=separator]')) return;
    const reach = (left: number, top: number) => {
      let length = 0;
      while (length < 24 && hits(x + left * length, y + top * length)) length += 0.5;
      return length;
    };
    const [width, height] = [reach(-1, 0) + reach(1, 0), reach(0, -1) + reach(0, 1)];
    const minimum = innerWidth < 700 && !this.isInSentence(owner) ? 44 : 24;
    if (width < minimum || height < minimum) this.problems.add(`target under ${minimum} px: ${this.name(owner)} ${width}x${height}`);
  }

  // No celular todo alvo tem 44 px, menos o link no meio de frase: mais alto, ele cobriria as linhas vizinhas.
  isInSentence(owner: Element): boolean {
    return owner.matches('p > a:not(.btn)') && owner.parentElement!.textContent!.trim() !== owner.textContent!.trim();
  }

  rgba(color: string): Color {
    if (!this.colors.has(color)) {
      this.brush.clearRect(0, 0, 1, 1);
      this.brush.fillStyle = color;
      this.brush.fillRect(0, 0, 1, 1);
      const [red, green, blue, alpha] = this.brush.getImageData(0, 0, 1, 1).data;
      this.colors.set(color, [red!, green!, blue!, alpha! / 255]);
    }
    return this.colors.get(color)!;
  }

  over([red, green, blue, alpha]: Color, under: Color): Color {
    const mix = (value: number, below: number) => value * alpha + below * (1 - alpha);
    return [mix(red, under[0]), mix(green, under[1]), mix(blue, under[2]), 1];
  }

  luminance([red, green, blue]: Color): number {
    const [first, second, third] = [red, green, blue].map((value) => value / 255).map((value) => (value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4));
    return 0.2126 * first! + 0.7152 * second! + 0.0722 * third!;
  }

  paper(node: Element): Color {
    const layers = [...this.ancestors(node), document.documentElement].map((each) => this.rgba(getComputedStyle(each).backgroundColor));
    return layers.reduceRight<Color>((under, layer) => this.over(layer, under), [255, 255, 255, 1]);
  }

  checkContrast(): void {
    for (const owner of new Set([...this.lines, ...this.controls].map((piece) => piece.owner))) {
      if (owner.closest(':disabled, [aria-disabled=true]')) continue;
      const isField = owner.matches('input:not([type=checkbox], [type=radio]), select, textarea');
      if (!isField && !this.lines.some((line) => line.owner === owner)) continue;
      const isBlank = owner.matches('input:placeholder-shown');
      const { color, fontSize, fontWeight } = getComputedStyle(owner, isBlank ? '::placeholder' : null);
      const ink = this.rgba(color);
      if (ink[3] === 0) continue;
      const pixels = parseFloat(fontSize);
      const minimum = pixels >= 24 || (pixels >= 18.66 && Number(fontWeight) >= 700) ? 3 : 4.5;
      const opacity = this.ancestors(owner).reduce((total, each) => total * Number(getComputedStyle(each).opacity), ink[3]);
      const paper = this.paper(owner);
      const [low, high] = [this.luminance(this.over([ink[0], ink[1], ink[2], opacity], paper)), this.luminance(paper)].sort((first, second) => first - second);
      const found = (high! + 0.05) / (low! + 0.05);
      if (found < minimum) this.problems.add(`contrast ${found.toFixed(2)}, minimum ${minimum}: ${this.name(owner)}`);
    }
  }
}
