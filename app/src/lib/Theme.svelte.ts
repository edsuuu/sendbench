export type ThemeChoice = 'dark' | 'light' | 'system';

export class Theme {
  static readonly KEY = 'requisita.tema';
  static readonly LABELS: Record<ThemeChoice, string> = { dark: 'Tema escuro', light: 'Tema claro', system: 'Tema do sistema' };

  choice = $state<ThemeChoice>('dark');

  constructor() {
    const stored = localStorage.getItem(Theme.KEY);
    if (stored === 'light' || stored === 'system') this.choice = stored;
    this.#paint();
  }

  choose(choice: ThemeChoice): void {
    this.choice = choice;
    localStorage.setItem(Theme.KEY, choice);
    this.#paint();
  }

  #paint(): void {
    if (this.choice === 'system') delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = this.choice;
  }
}
