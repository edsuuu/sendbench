export class Clipboard {
  static write(text: Promise<string>): Promise<void> {
    if (typeof ClipboardItem === 'undefined') return text.then((value) => navigator.clipboard.writeText(value));
    const blob = text.then((value) => new Blob([value], { type: 'text/plain' }));
    return navigator.clipboard.write([new ClipboardItem({ 'text/plain': blob })]);
  }
}
