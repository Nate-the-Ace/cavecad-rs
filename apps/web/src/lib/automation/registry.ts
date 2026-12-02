// The automation registry: named, typed actions that do what the app's own functions do, so a script or an agent
// (through the MCP server, tools/cavecad-app-mcp) can use every function without pressing buttons. Pure: no DOM,
// no stores, so it is tested under node. Actions are registered by actions-*.ts; see
// docs/superpowers/specs/2026-12-01-automation-mcp-design.md.

/** The part of JSON Schema the actions use. */
export interface PropSchema {
  type: 'string' | 'number' | 'integer' | 'boolean' | 'object' | 'array';
  description?: string;
  enum?: (string | number)[];
  minimum?: number;
  maximum?: number;
  items?: PropSchema;
  properties?: Record<string, PropSchema>;
}
export interface Schema {
  type: 'object';
  properties?: Record<string, PropSchema>;
  required?: string[];
  additionalProperties?: false;
}

/** One thing the app can do. `run` calls the app's own function and does nothing more. */
export interface Action {
  /** Dotted, domain first: `shelf.open`. The MCP tool is `cavecad_shelf_open`. */
  id: string;
  title: string;
  description: string;
  input: Schema;
  /** False for an action that only reads. */
  mutates: boolean;
  /** Which phase of the automation roadmap built it. */
  phase: number;
  /** Allowed while the privacy gate, the landing or the tour is up (the `app.*` and `state.*` ones). */
  duringFirstRun?: boolean;
  /** `in`: the input carries `file` (the MCP server fills it from a `loadFrom` path); `out`: the value carries `file` (the server writes it to `saveTo`). */
  transfer?: 'in' | 'out';
  run: (input: any) => unknown | Promise<unknown>;
}

export type Result = { ok: true; value: unknown } | { ok: false; error: string };
export type ActionInfo = Omit<Action, 'run'>;

const TYPES: Record<string, (v: unknown) => boolean> = {
  string: (v) => typeof v === 'string',
  number: (v) => typeof v === 'number' && Number.isFinite(v),
  integer: (v) => typeof v === 'number' && Number.isInteger(v),
  boolean: (v) => typeof v === 'boolean',
  object: (v) => typeof v === 'object' && v !== null && !Array.isArray(v),
  array: (v) => Array.isArray(v),
};

function checkValue(name: string, v: unknown, s: PropSchema): string | null {
  if (!TYPES[s.type](v)) return `"${name}" must be ${s.type === 'integer' ? 'a whole number' : `a ${s.type}`}.`;
  if (s.enum && !s.enum.includes(v as string | number)) return `"${name}" must be one of: ${s.enum.join(', ')}.`;
  if (typeof v === 'number') {
    if (s.minimum !== undefined && v < s.minimum) return `"${name}" must be at least ${s.minimum}.`;
    if (s.maximum !== undefined && v > s.maximum) return `"${name}" must be at most ${s.maximum}.`;
  }
  return null;
}

/** A sentence saying what is wrong with `input`, or null when it fits the schema. */
export function validate(input: unknown, schema: Schema): string | null {
  if (!TYPES.object(input)) return 'The input must be an object.';
  const o = input as Record<string, unknown>;
  for (const key of schema.required ?? []) if (o[key] === undefined) return `"${key}" is required.`;
  for (const [key, v] of Object.entries(o)) {
    const s = schema.properties?.[key];
    if (!s) {
      if (schema.additionalProperties === false) return `"${key}" is not an input of this action.`;
      continue;
    }
    const bad = checkValue(key, v, s);
    if (bad) return bad;
  }
  return null;
}

export interface RegistryOptions {
  /** A sentence when this action may not run right now (a gate is up), else null. */
  blocked?: (a: Action) => string | null;
}

export function createRegistry(opts: RegistryOptions = {}) {
  const actions = new Map<string, Action>();
  let tail: Promise<unknown> = Promise.resolve();

  async function exec(id: string, input: unknown): Promise<Result> {
    const a = actions.get(id);
    if (!a) return { ok: false, error: `No such action: ${id}.` };
    const bad = validate(input ?? {}, a.input);
    if (bad) return { ok: false, error: bad };
    const stop = opts.blocked?.(a);
    if (stop) return { ok: false, error: stop };
    try {
      const value = await a.run(input ?? {});
      return { ok: true, value: value === undefined ? null : value };
    } catch (e) {
      const text = e instanceof Error ? e.message : String(e);
      return { ok: false, error: text.split('\n')[0] };
    }
  }

  return {
    register(a: Action) {
      if (actions.has(a.id)) throw new Error(`Action ${a.id} is registered twice.`);
      actions.set(a.id, a);
    },
    /** What can be called: everything but the function. */
    list(): ActionInfo[] {
      return [...actions.values()].map(({ run: _run, ...info }) => info);
    },
    /** Runs one action. Calls are queued, so a script never interleaves two edits. */
    run(id: string, input: unknown = {}): Promise<Result> {
      const p = tail.then(() => exec(id, input));
      tail = p.then(() => undefined, () => undefined);
      return p;
    },
  };
}
