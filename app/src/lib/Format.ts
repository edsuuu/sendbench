export class Format {
  static readonly #number = new Intl.NumberFormat('pt-BR', { maximumFractionDigits: 1 });
  static readonly #units = ['B', 'KB', 'MB', 'GB'];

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
