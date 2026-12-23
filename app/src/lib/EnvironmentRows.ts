import type { Environment, Variables } from './ipc';

export interface EnvironmentRow {
  id: number;
  name: string;
  value: string;
  secret: boolean;
}

export class EnvironmentRows {
  readonly rows: EnvironmentRow[] = [];

  static from(environment: Environment): EnvironmentRows {
    const rowsOf = (variables: Variables, secret: boolean) =>
      Object.entries(variables).map(([name, value]) => ({ name, value, secret }));
    const rows = [...rowsOf(environment.variables, false), ...rowsOf(environment.local_variables, true)];
    return { rows: rows.map((row, id) => ({ id, ...row })) };
  }

  static blank({ rows }: EnvironmentRows): EnvironmentRow {
    return { id: Math.max(-1, ...rows.map(({ id }) => id)) + 1, name: '', value: '', secret: false };
  }

  static join(saved: EnvironmentRows, edited: EnvironmentRows, onDisk: Environment): EnvironmentRows {
    const before = EnvironmentRows.toEnvironment(onDisk.name, saved);
    const shared = EnvironmentRows.#joinLayer(edited.rows, before.variables, onDisk.variables, false);
    const rows = EnvironmentRows.#joinLayer(shared, before.local_variables, onDisk.local_variables, true);
    return rows === edited.rows ? edited : { rows };
  }

  static toEnvironment(name: string, { rows }: EnvironmentRows): Environment {
    return {
      name,
      variables: EnvironmentRows.#variables(rows.filter((row) => !row.secret)),
      local_variables: EnvironmentRows.#variables(rows.filter((row) => row.secret)),
      lossy: false,
      local_lossy: false,
    };
  }

  static #joinLayer(edited: EnvironmentRow[], saved: Variables, onDisk: Variables, secret: boolean): EnvironmentRow[] {
    const before = new Map(Object.entries(saved));
    const after = new Map(Object.entries(onDisk));
    let rows = edited;
    for (const name of new Set([...before.keys(), ...after.keys()])) {
      const value = after.get(name);
      const index = rows.findIndex((row) => row.secret === secret && row.name.trim() === name);
      const row = rows[index];
      if (value === before.get(name) || value === row?.value) continue;
      if (row?.value !== before.get(name)) {
        throw new Error(`o valor de ${name} mudou no arquivo enquanto você editava. Descarte a edição para ver o valor novo`);
      }
      if (value === undefined) rows = rows.toSpliced(index, 1);
      else if (row) rows = rows.with(index, { ...row, value });
      else rows = [...rows, { id: Math.min(0, ...rows.map(({ id }) => id)) - 1, name, value, secret }];
    }
    return rows;
  }

  static #variables(rows: EnvironmentRow[]): Variables {
    const variables: Variables = {};
    for (const row of rows) {
      const name = row.name.trim();
      if (name === '' && row.value !== '') throw new Error('Há um valor sem nome de variável.');
      if (name === '') continue;
      if (Object.hasOwn(variables, name)) throw new Error(`A variável ${name} aparece duas vezes.`);
      variables[name] = row.value;
    }
    return variables;
  }
}
