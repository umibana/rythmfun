import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

const source = await readFile(new URL('../src/js/weather.js', import.meta.url), 'utf8').catch(() => '');
const weather = await import(`data:text/javascript;base64,${Buffer.from(source).toString('base64')}`);
const NOW = 1792670400000;
const MINUTE = 60000;
const endpoint = 'https://api.open-meteo.com/v1/forecast?latitude=-33.4489&longitude=-70.6693&current=temperature_2m,weather_code,is_day&timezone=America%2FSantiago&timeformat=unixtime';
const payload = (current = {}) => ({ latitude: -33.45, longitude: -70.65, generationtime_ms: 0.05,
  utc_offset_seconds: -10800, timezone: 'America/Santiago', timezone_abbreviation: 'GMT-3', elevation: 570,
  current_units: { time: 'unixtime', interval: 'seconds', temperature_2m: '°C', weather_code: 'wmo code', is_day: '' },
  current: { time: NOW / 1000, interval: 900, temperature_2m: 21.5, weather_code: 0, is_day: 1, ...current } });
const response = (data = payload()) => ({ ok: true, status: 200, json: async () => data });
const memory = () => { const values = new Map(); return { getItem: key => values.get(key) ?? null,
  setItem: (key, value) => values.set(key, value) }; };
function client(options = {}) {
  assert.equal(typeof weather.createWeatherClient, 'function', 'weather client factory is exported');
  return weather.createWeatherClient({ storage: memory(), now: () => NOW, ...options });
}

test('returns Santiago weather with timestamps and requests only the fixed public endpoint', async () => {
  const result = await client({ fetcher: async (url, options) => {
    assert.equal(url, endpoint); assert.ok(options.signal instanceof AbortSignal); return response();
  } }).get();
  assert.deepEqual(result, { temperature: 21.5, description: 'Despejado', icon: '☀', observedAt: NOW,
    fetchedAt: NOW, stale: false, offline: false });
  assert.equal(typeof weather.getSantiagoWeather, 'function');
});

test('fresh persisted cache avoids another network request across client instances', async () => {
  const storage = memory();
  await client({ storage, fetcher: async () => response() }).get();
  const result = await client({ storage, now: () => NOW + 14 * MINUTE,
    fetcher: () => assert.fail('fresh cache must not query weather') }).get();
  assert.equal(result.temperature, 21.5); assert.equal(result.fetchedAt, NOW); assert.equal(result.offline, false);
});

test('failed refresh returns cached weather visibly stale and offline', async () => {
  const storage = memory();
  await client({ storage, fetcher: async () => response() }).get();
  const result = await client({ storage, now: () => NOW + 16 * MINUTE,
    fetcher: async () => { throw new TypeError('Failed to fetch'); } }).get();
  assert.equal(result.stale, true); assert.equal(result.offline, true); assert.equal(result.fetchedAt, NOW);
});

test('cache older than six hours cannot be shown after a failed refresh', async () => {
  const storage = memory();
  await client({ storage, fetcher: async () => response() }).get();
  await assert.rejects(client({ storage, now: () => NOW + 361 * MINUTE,
    fetcher: async () => { throw new Error('network'); } }).get(), /No se pudo obtener/);
});

test('old provider observations remain stale even immediately after fetching', async () => {
  const result = await client({ fetcher: async () => response(payload({ time: (NOW - 91 * MINUTE) / 1000 })) }).get();
  assert.equal(result.stale, true); assert.equal(result.offline, false);
});

test('rejects malformed JSON and invalid provider values with readable errors', async () => {
  for (const current of [{ temperature_2m: null }, { temperature_2m: NaN }, { temperature_2m: 100 },
    { temperature_2m: '21' }, { weather_code: 999 }, { time: null }, { time: (NOW + 3600000) / 1000 }, { is_day: 2 }]) {
    await assert.rejects(client({ fetcher: async () => response(payload(current)) }).get(), /datos.*válidos/i);
  }
  await assert.rejects(client({ fetcher: async () => response(null) }).get(), /datos.*válidos/i);
  await assert.rejects(client({ fetcher: async () => ({ ok: true, json: async () => { throw new SyntaxError('bad json'); } }) }).get(), /datos.*válidos/i);
});

test('HTTP failure is rejected instead of treating its body as weather', async () => {
  await assert.rejects(client({ fetcher: async () => ({ ok: false, status: 503, json: async () => payload() }) }).get(), /servicio.*503/i);
});

test('timeout aborts request and rejects even when transport never settles', async () => {
  let signal;
  const pending = client({ timeoutMs: 5, fetcher: (_, options) => { signal = options.signal; return new Promise(() => {}); } }).get();
  await assert.rejects(pending, /tiempo de espera/i);
  assert.equal(signal.aborted, true);
});

test('concurrent requests share one network operation', async () => {
  let complete; let requests = 0;
  const instance = client({ fetcher: () => { requests++; return new Promise(resolve => { complete = resolve; }); } });
  const first = instance.get(); const second = instance.get();
  await Promise.resolve();
  complete(response());
  assert.deepEqual(await first, await second); assert.equal(requests, 1);
});

test('disabled storage never prevents a successful request', async () => {
  const result = await client({ storage: { getItem() { throw new Error('disabled'); }, setItem() { throw new Error('disabled'); } },
    fetcher: async () => response() }).get();
  assert.equal(result.temperature, 21.5);
});

test('WMO weather conditions use Spanish descriptions and a moon for clear nights', async () => {
  for (const [code, day, description, icon] of [[0, 0, 'Despejado', '☾'], [3, 1, 'Nublado', '☁'],
    [45, 1, 'Niebla', '≋'], [51, 1, 'Llovizna', '☂'], [61, 1, 'Lluvia', '☂'],
    [71, 1, 'Nieve', '❄'], [80, 1, 'Chubascos', '☂'], [95, 1, 'Tormenta', 'ϟ']]) {
    const result = await client({ fetcher: async () => response(payload({ weather_code: code, is_day: day })) }).get();
    assert.equal(result.description, description); assert.equal(result.icon, icon);
  }
});
