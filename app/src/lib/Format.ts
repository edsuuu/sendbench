export class Format {
  static readonly #number = new Intl.NumberFormat('pt-BR', { maximumFractionDigits: 1 });
  static readonly #units = ['B', 'KB', 'MB', 'GB'];

  static readonly #clock = new Intl.DateTimeFormat('pt-BR', { hour: '2-digit', minute: '2-digit', second: '2-digit' });
  static readonly #relative = new Intl.RelativeTimeFormat('pt-BR');

  static clock(at: number): string {
    return Format.#clock.format(at);
  }

  static ago(at: number, now: number): string {
    const minutes = Math.floor((now - at) / 60_000);
    if (minutes < 1) return 'agora mesmo';
    if (minutes < 60) return Format.#relative.format(-minutes, 'minute');
    if (minutes < 24 * 60) return Format.#relative.format(-Math.floor(minutes / 60), 'hour');
    return Format.#relative.format(-Math.floor(minutes / 1440), 'day');
  }

  static size(bytes: number): string {
    const unit = Math.min(Math.floor(Math.log2(Math.max(bytes, 1)) / 10), Format.#units.length - 1);
    return `${Format.#number.format(bytes / 1024 ** unit)} ${Format.#units[unit]}`;
  }

  static time(milliseconds: number): string {
    return milliseconds < 1000 ? `${milliseconds} ms` : `${Format.#number.format(milliseconds / 1000)} s`;
  }

  static error(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }
}
