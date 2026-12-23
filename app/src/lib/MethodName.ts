/* Abreviação dos métodos portada de method-tag.tsx do Insomnia (Apache-2.0), alterada. Ver NOTICE. */
export class MethodName {
  static short(method: string): string {
    if (method === 'DELETE' || method === 'OPTIONS') return method.slice(0, 3);
    return method.length > 4 ? method.replace(/[aeiouy]/gi, '').slice(0, 4) : method;
  }
}
