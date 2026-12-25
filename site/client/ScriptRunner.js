// O mesmo script do arquivo, com a parte de rq que a coleção desta página usa.
export class ScriptRunner {
  static run(script, { status, text }) {
    const tests = [];
    const check = (isRight, message) => {
      if (!isRight) throw new Error(message);
    };
    const rq = {
      response: { text: () => text, to: { have: { status: (wanted) => check(status === wanted, `status: expected ${status} to equal ${wanted}`) } } },
      expect: (value) => ({ to: { include: (part) => check(value.includes(part), `o corpo não tem '${part}'`) } }),
      test: (name, body) => {
        try {
          body();
          tests.push({ name, isPassed: true });
        } catch (error) {
          tests.push({ name, isPassed: false, message: error.message });
        }
      },
    };
    new Function('rq', script)(rq);
    return tests;
  }
}
