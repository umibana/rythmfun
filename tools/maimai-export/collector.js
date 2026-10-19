/* Injected only into the user's already authenticated maimai DX NET tab. */
async function collectMaimai(config) {
  'use strict';
  if (location.origin !== 'https://maimaidx.jp' || !location.pathname.startsWith('/maimai-mobile/')) {
    throw new Error('Ejecuta el extractor dentro de https://maimaidx.jp/maimai-mobile/ con tu sesión abierta.');
  }
  if (document.getElementById('rythm-maimai-export')) throw new Error('El extractor ya está abierto. Recarga la página para repetir.');
  const panel = document.createElement('section');
  panel.id = 'rythm-maimai-export';
  panel.style.cssText = 'position:fixed;z-index:2147483647;inset:20px 20px auto auto;max-width:440px;padding:24px;background:#151b29;color:#fff;border:2px solid #80e8cc;border-radius:16px;font:16px/1.5 system-ui;box-shadow:0 8px 40px #0009;text-align:left';
  const title = document.createElement('strong');
  title.textContent = 'Exportador maimai → AquaDX';
  const status = document.createElement('p');
  const controls = document.createElement('div');
  panel.append(title, status, controls);
  document.body.append(panel);
  function button(label, action) {
    const element = document.createElement('button');
    element.type = 'button';
    element.textContent = label;
    element.style.cssText = 'margin:5px;padding:10px;cursor:pointer;color:#10131c;background:#80e8cc;border:0;border-radius:6px';
    element.addEventListener('click', action);
    controls.append(element);
    return element;
  }
  const abort = new AbortController();
  const cancel = button('Cancelar', () => abort.abort());
  async function page(path) {
    const response = await fetch(path, { credentials: 'same-origin', signal: abort.signal, redirect: 'follow' });
    if (!response.ok) throw new Error(`Error HTTP ${response.status}`);
    const url = new URL(response.url);
    if (url.origin !== location.origin || !url.pathname.startsWith('/maimai-mobile/') || /login|auth|error/i.test(url.pathname)) {
      throw new Error('La sesión caducó o NET devolvió una página de error.');
    }
    return new DOMParser().parseFromString(await response.text(), 'text/html');
  }
  function download(name, object) {
    const blobUrl = URL.createObjectURL(new Blob([JSON.stringify(object, null, 2)], { type: 'application/json;charset=utf-8' }));
    const anchor = document.createElement('a');
    anchor.href = blobUrl;
    anchor.download = name;
    anchor.click();
    setTimeout(() => URL.revokeObjectURL(blobUrl), 10000);
  }
  const rows = [];
  try {
    status.textContent = 'Leyendo el nombre del jugador…';
    const home = await page('/maimai-mobile/home/');
    const userName = home.querySelector('.name_block')?.textContent.trim();
    if (!userName) throw new Error('No pude leer el nombre del jugador. Comprueba que la sesión siga abierta.');
    const labels = ['BASIC', 'ADVANCED', 'EXPERT', 'MASTER', 'Re:MASTER'];
    for (let difficulty = 0; difficulty < labels.length; difficulty++) {
      status.textContent = `${userName} · ${labels[difficulty]} (${difficulty + 1}/5)…`;
      if (difficulty) await new Promise((resolve, reject) => {
        const onAbort = () => { clearTimeout(timer); reject(new Error('Cancelado')); };
        const timer = setTimeout(() => { abort.signal.removeEventListener('abort', onAbort); resolve(); }, 1200);
        abort.signal.addEventListener('abort', onAbort, { once: true });
        if (abort.signal.aborted) onAbort();
      });
      const doc = await page(`/maimai-mobile/record/musicGenre/search/?genre=99&diff=${difficulty}`);
      rows.push(...MaimaiExport.parsePage(doc, difficulty));
    }
    const result = MaimaiExport.convert(rows, config.catalog, config.schema, userName);
    result.report.capturedAt = new Date().toISOString();
    result.report.catalogSongs = config.catalog.length;
    result.report.catalogBuiltAt = config.builtAt;
    result.report.rawRows = rows;
    cancel.remove();
    const skipped = result.report.unmatched.length + result.report.ambiguous.length;
    status.textContent = `${userName}: ${result.report.exported} registros convertidos de ${rows.length}. ${skipped} sin correspondencia. La importación incremental añade récords sin reemplazar tu perfil; no cambia el rating ni reconstruye el historial.`;
    const safeName = userName.replace(/[<>:"/\\|?*\u0000-\u001f]/g, '_');
    const stem = `AquaDX_maimai2_export_${safeName}_DXNET`;
    if (result.report.exported) button('Guardar scores para AquaDX', () => download(`${stem}_scores.json`, MaimaiExport.incrementalImport(result.data)));
    button('Guardar informe y captura', () => download(`${stem}_informe.json`, result.report));
    button('Cerrar', () => panel.remove());
  } catch (error) {
    cancel.remove();
    status.textContent = `Extracción detenida: ${error.message}`;
    if (rows.length) button('Guardar captura parcial', () => download('maimai_captura_parcial.json', { partial: true, error: error.message, rows }));
    button('Cerrar', () => panel.remove());
    console.error('[maimai-export]', error);
  }
}
