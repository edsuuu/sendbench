export class ScriptCompletion {
  static readonly NAMES = [
    'test',
    'expect',
    'request.method',
    'request.url',
    'request.body',
    'request.headers.get',
    'request.headers.set',
    'request.headers.add',
    'request.headers.upsert',
    'request.headers.remove',
    'response.status',
    'response.code',
    'response.statusText',
    'response.headers.get',
    'response.text',
    'response.json',
    'response.responseTime',
    'response.size',
    'response.to.have.status',
    'response.to.have.header',
    'response.to.be.ok',
    'variables.get',
    'variables.set',
    'collectionVariables.get',
    'collectionVariables.set',
    'environment.get',
    'environment.set',
    'environment.unset',
    'info.requestName',
  ];

  static at(before: string): { from: number; prefix: string } | null {
    const found = /(?<![\w$.])(?:rq|pm|insomnia)\.([\w.]*)$/.exec(before);
    return found && { from: before.length - found[1]!.length, prefix: found[1]! };
  }
}
