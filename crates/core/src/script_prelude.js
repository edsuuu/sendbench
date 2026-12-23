// Monta `rq` antes do script da pessoa e devolve a função que colhe o resultado.
// `loadChai`, `input` e `body` são parâmetros: nada disso fica no escopo global.
(function (loadChai, input, body) {
  'use strict';

  const { parse, stringify } = JSON;
  const ASYNC_TEST = 'teste assíncrono não é suportado';
  const tests = [];
  const logs = [];

  const { expect, config } = loadChai(
    class EventTarget {
      addEventListener() {}
      dispatchEvent() {}
    },
    class Event {},
  );
  // Valor cortado no meio escaparia da máscara de segredos dos relatórios.
  config.truncateThreshold = 0;

  // Sem isto `rq.response.to.be.json` seria só `undefined`, e o teste passaria.
  const closed = (name, members) =>
    new Proxy(members, {
      get(target, key) {
        if (key in target || typeof key === 'symbol' || key === 'then' || key === 'toJSON') {
          return target[key];
        }
        throw new TypeError(`${name}.${key} não é suportado`);
      },
    });

  const describe = (error) => {
    if (!(error instanceof Error)) return String(error);
    if (error.name === 'AssertionError') return String(error.message);
    return `${error.name}: ${error.message}`;
  };

  const format = (value) => {
    if (typeof value === 'string') return value;
    if (value instanceof Error) return describe(value);
    try {
      return stringify(value) ?? String(value);
    } catch {
      return String(value);
    }
  };
  const log = (...values) => {
    logs.push(values.map(format).join(' '));
  };

  const isAsync = (returned) => {
    if (returned === null || !['object', 'function'].includes(typeof returned)) return false;
    // Um gerador devolvido é um corpo de teste que nunca rodou.
    const tag = Object.prototype.toString.call(returned);
    return typeof returned.then === 'function' || /Generator\]$/.test(tag);
  };

  const test = (name, run) => {
    const result = { name: String(name), passed: false, message: 'o teste não terminou' };
    tests.push(result);
    if (typeof run !== 'function') {
      result.message = 'falta a função do teste';
      return;
    }
    if (run.length > 0) {
      result.message = ASYNC_TEST;
      return;
    }
    try {
      if (isAsync(run())) {
        result.message = ASYNC_TEST;
        return;
      }
      result.passed = true;
      result.message = null;
    } catch (error) {
      result.message = describe(error);
    }
  };

  const toText = (name, value) => {
    if (value === undefined) throw new TypeError(`o valor de "${name}" é undefined`);
    if (value === null) return '';
    return typeof value === 'object' ? stringify(value) : String(value);
  };

  const layer = (values) => new Map(Object.entries(values));
  const collection = layer(input.collection);
  const shared = layer(input.environment.variables);
  const local = layer(input.environment.local_variables);
  const runtime = layer(input.runtime);
  const overrides = layer(input.overrides);
  const environment = new Map();
  const defined = [];

  const getFrom =
    (...layers) =>
    (name) =>
      layers.find((values) => values.has(name))?.get(name);
  const define = (values, name, value) => {
    const text = toText(name, value);
    defined.push(text);
    values.set(String(name), text);
  };
  const setRuntime = (name, value) => define(runtime, name, value);

  const isNamed = (name) => {
    const wanted = String(name).toLowerCase();
    return (header) => header.name.toLowerCase() === wanted;
  };
  const headerOf = (headers, name) =>
    headers.filter((header) => !header.disabled).find(isNamed(name))?.value;

  let headers = input.request.headers;
  const addHeader = (name, value) => {
    const header = { name: toText('key', name), value: toText(name, value) };
    headers.push(header);
    // Se a request nem sair, só aqui se sabe que este valor é uma credencial.
    if (/^((proxy-)?authorization|cookie)$/i.test(header.name)) {
      defined.push(header.value, header.value.replace(/^\S+\s+/, ''));
    }
  };
  const removeHeader = (name) => {
    const isRemoved = isNamed(name);
    headers = headers.filter((header) => !isRemoved(header));
  };
  const setHeader = (name, value) => {
    removeHeader(name);
    addHeader(name, value);
  };

  const sentBody = input.request.body;
  const request = {
    method: input.request.method,
    url: input.request.url,
    // Texto no corpo comum; em formulário e multipart, o objeto como está no YAML.
    body: sentBody?.type === 'raw' ? sentBody.text : (sentBody ?? null),
    headers: closed('request.headers', {
      get: (name) => headerOf(headers, name),
      set: setHeader,
      add: ({ key, value }) => addHeader(key, value),
      upsert: ({ key, value }) => setHeader(key, value),
      remove: removeHeader,
    }),
  };
  const bodyToSend = () => {
    if (request.body === null || request.body === undefined) return undefined;
    if (typeof request.body !== 'string') return request.body;
    return { type: 'raw', content_type: sentBody?.content_type ?? '', text: request.body };
  };

  // Com só o começo, `to.not.include('erro')` passaria sem ter visto o resto.
  const wholeBody = (received) => {
    if (!received.truncated) return body;
    throw new Error('a resposta passou de 5 MB e o script não a recebe inteira');
  };

  const responseFrom = (received) => ({
    status: received.status,
    code: received.status,
    statusText: received.status_text,
    responseTime: received.elapsed_ms,
    size: received.size_bytes,
    headers: closed('response.headers', { get: (name) => headerOf(received.headers, name) }),
    text: () => wholeBody(received),
    json: () => parse(wholeBody(received)),
    to: closed('response.to', {
      have: closed('response.to.have', {
        status: (wanted) => {
          const actual = typeof wanted === 'string' ? received.status_text : received.status;
          expect(actual, 'status').to.equal(wanted);
        },
        header: (name, ...wanted) => {
          const actual = headerOf(received.headers, name);
          expect(actual, `header ${name}`).to.not.equal(undefined);
          if (wanted.length > 0) expect(actual, `header ${name}`).to.equal(wanted[0]);
        },
      }),
      be: closed('response.to.be', {
        get ok() {
          expect(received.status, 'status').to.be.within(200, 299);
          return undefined;
        },
      }),
    }),
  });

  const rq = closed('rq', {
    test,
    expect,
    request,
    response: input.response ? responseFrom(input.response) : undefined,
    variables: closed('variables', {
      get: getFrom(overrides, runtime, local, shared, collection),
      set: setRuntime,
    }),
    collectionVariables: closed('collectionVariables', {
      get: getFrom(overrides, runtime, collection),
      set: setRuntime,
    }),
    environment: closed('environment', {
      get: getFrom(overrides, local, shared),
      set: (name, value) => {
        define(local, name, value);
        environment.set(String(name), local.get(String(name)));
        // Vale a última gravação, venha ela de onde vier.
        runtime.delete(String(name));
      },
      unset: (name) => {
        local.delete(String(name));
        environment.set(String(name), null);
      },
    }),
    info: closed('info', { requestName: input.request_name }),
  });
  Object.assign(globalThis, {
    rq,
    pm: rq,
    insomnia: rq,
    console: { log, warn: log, error: log },
  });

  return () =>
    stringify({
      request: {
        method: String(request.method),
        url: String(request.url),
        headers,
        body: bodyToSend(),
      },
      runtime: Object.fromEntries(runtime),
      environment: Object.fromEntries(environment),
      defined,
      tests,
      logs,
    });
})
