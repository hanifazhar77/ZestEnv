import { createInterface } from 'node:readline';
import { expect } from 'chai';

/**
 * ZestEnv Bruno Bridge
 * Reads newline-delimited JSON-RPC commands from stdin to run Bruno tests/scripts
 * or convert Postman v2.1 / OpenAPI 3.0 collections using @usebruno/converters.
 */
const rl = createInterface({ input: process.stdin, crlfDelay: Infinity });

rl.on('line', async (line) => {
  if (!line.trim()) return;
  try {
    const req = JSON.parse(line);
    if (req.action === 'run_tests') {
      const results = [];
      const testFn = (name, fn) => {
        try {
          fn();
          results.push({ name, passed: true, error: null });
        } catch (err) {
          results.push({ name, passed: false, error: err?.message ?? String(err) });
        }
      };
      const res = {
        status: req.response.status,
        body: tryParseJson(req.response.body),
        headers: req.response.headers,
        responseTime: req.response.duration_ms,
      };
      const bru = {
        getEnvVar: (k) => req.env?.[k],
        setEnvVar: (k, v) => {
          if (req.env) req.env[k] = v;
        },
      };
      const runner = new Function('test', 'expect', 'res', 'bru', req.script || '');
      runner(testFn, expect, res, bru);
      process.stdout.write(JSON.stringify({ ok: true, results, env: req.env }) + '\n');
    } else if (req.action === 'convert_postman') {
      const { postmanToBruno } = await import('@usebruno/converters');
      const brunoCol = await postmanToBruno(req.payload);
      process.stdout.write(JSON.stringify({ ok: true, collection: brunoCol }) + '\n');
    } else if (req.action === 'convert_openapi') {
      const { openApiToBruno } = await import('@usebruno/converters');
      const brunoCol = openApiToBruno(req.payload);
      process.stdout.write(JSON.stringify({ ok: true, collection: brunoCol }) + '\n');
    } else {
      process.stdout.write(JSON.stringify({ ok: false, error: `Unknown action: ${req.action}` }) + '\n');
    }
  } catch (err) {
    process.stdout.write(JSON.stringify({ ok: false, error: err?.message ?? String(err) }) + '\n');
  }
});

function tryParseJson(str) {
  try {
    return JSON.parse(str);
  } catch {
    return str;
  }
}
