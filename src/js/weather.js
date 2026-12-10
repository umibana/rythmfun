const ENDPOINT = 'https://api.open-meteo.com/v1/forecast?latitude=-33.4489&longitude=-70.6693&current=temperature_2m,weather_code,is_day&timezone=America%2FSantiago&timeformat=unixtime';
const CACHE_KEY = 'rythmfun:santiago-weather:v1';
const MINUTE = 60_000;
const FRESH_FOR = 15 * MINUTE;
const MAX_CACHE_AGE = 6 * 60 * MINUTE;
const MAX_OBSERVATION_AGE = 90 * MINUTE;
const INVALID_DATA = 'El servicio meteorológico no entregó datos válidos.';

function condition(code, isDay) {
  if (code === 0) return ['Despejado', isDay ? '☀' : '☾'];
  if (code === 1) return ['Mayormente despejado', isDay ? '☀' : '☾'];
  if (code === 2) return ['Parcialmente nublado', '☁'];
  if (code === 3) return ['Nublado', '☁'];
  if ([45, 48].includes(code)) return ['Niebla', '≋'];
  if ([51, 53, 55, 56, 57].includes(code)) return ['Llovizna', '☂'];
  if ([61, 63, 65, 66, 67].includes(code)) return ['Lluvia', '☂'];
  if ([71, 73, 75, 77].includes(code)) return ['Nieve', '❄'];
  if ([80, 81, 82].includes(code)) return ['Chubascos', '☂'];
  if ([85, 86].includes(code)) return ['Chubascos de nieve', '❄'];
  if ([95, 96, 99].includes(code)) return ['Tormenta', 'ϟ'];
  throw new Error(INVALID_DATA);
}

function validTemperature(value) {
  return typeof value === 'number' && Number.isFinite(value) && value >= -90 && value <= 60;
}

function parseWeather(payload, fetchedAt) {
  const current = payload?.current;
  if (!current || !validTemperature(current.temperature_2m) ||
      !Number.isFinite(current.time) || current.time <= 0 || current.time * 1000 > fetchedAt + 5 * MINUTE ||
      ![0, 1].includes(current.is_day)) throw new Error(INVALID_DATA);
  const [description, icon] = condition(current.weather_code, current.is_day);
  const observedAt = current.time * 1000;
  return { temperature: current.temperature_2m, description, icon, observedAt, fetchedAt,
    stale: fetchedAt - observedAt > MAX_OBSERVATION_AGE, offline: false };
}

function defaultStorage() {
  try { return globalThis.localStorage; } catch { return undefined; }
}

export function createWeatherClient({ fetcher = (...args) => globalThis.fetch(...args),
  storage = defaultStorage(), now = () => Date.now(), timeoutMs = 8000 } = {}) {
  let cached;
  let pending;

  function readCache(timestamp) {
    if (!cached) {
      try {
        const record = JSON.parse(storage?.getItem(CACHE_KEY) ?? 'null');
        if (record?.version === 1) cached = record.weather;
      } catch { /* Storage may be disabled or contain an older, invalid value. */ }
    }
    if (!cached || !validTemperature(cached.temperature) ||
        typeof cached.description !== 'string' || !cached.description || typeof cached.icon !== 'string' || !cached.icon ||
        !Number.isFinite(cached.fetchedAt) || !Number.isFinite(cached.observedAt) || cached.observedAt <= 0 ||
        cached.observedAt > cached.fetchedAt + 5 * MINUTE || cached.fetchedAt > timestamp ||
        timestamp - cached.fetchedAt > MAX_CACHE_AGE || timestamp - cached.observedAt > MAX_CACHE_AGE) return null;
    return { ...cached, stale: timestamp - cached.observedAt > MAX_OBSERVATION_AGE, offline: false };
  }

  async function refresh() {
    const controller = new AbortController();
    let timer;
    try {
      const operation = (async () => {
        let response;
        try { response = await fetcher(ENDPOINT, { signal: controller.signal }); }
        catch { throw new Error('No se pudo obtener el clima de Santiago. Revisa la conexión.'); }
        if (!response?.ok) throw new Error(`El servicio meteorológico no está disponible (${response?.status ?? 'sin respuesta'}).`);
        let payload;
        try { payload = await response.json(); }
        catch { throw new Error(INVALID_DATA); }
        return parseWeather(payload, now());
      })();
      const timeout = new Promise((_, reject) => {
        timer = setTimeout(() => {
          reject(new Error('Se agotó el tiempo de espera del clima de Santiago.'));
          controller.abort();
        }, timeoutMs);
      });
      const result = await Promise.race([operation, timeout]);
      cached = result;
      try { storage?.setItem(CACHE_KEY, JSON.stringify({ version: 1, weather: result })); }
      catch { /* The in-memory cache remains available when storage is disabled. */ }
      return { ...result };
    } catch (error) {
      const fallback = readCache(now());
      if (fallback) return { ...fallback, stale: true, offline: true };
      throw error;
    } finally {
      clearTimeout(timer);
    }
  }

  function get() {
    if (pending) return pending;
    const timestamp = now();
    const fresh = readCache(timestamp);
    if (fresh && timestamp - fresh.fetchedAt < FRESH_FOR) return Promise.resolve(fresh);
    pending = refresh().finally(() => { pending = undefined; });
    return pending;
  }

  return { get };
}

const santiagoWeather = createWeatherClient();
export async function getSantiagoWeather() {
  return santiagoWeather.get();
}
