/* Shared by the standalone browser collector and Node verification. No network access. */
(() => {
  'use strict';
  const normalize = text => String(text).normalize('NFKC').replace(/\s+/gu, ' ').trim();
  const comboCodes = { '': 0, fc: 1, fcp: 2, ap: 3, app: 4 };
  const syncCodes = { '': 0, fs: 1, fsp: 2, fsd: 3, fsdp: 4, sync: 5 };
  const iconAliases = { fcplus: 'fcp', applus: 'app', fsplus: 'fsp',
    fdx: 'fsd', fdxp: 'fsdp', fdxplus: 'fsdp', fsdplus: 'fsdp' };
  const rankIcons = ['d', 'c', 'b', 'bb', 'bbb', 'a', 'aa', 'aaa', 's', 'sp',
    'splus', 'ss', 'ssp', 'ssplus', 'sss', 'sssp', 'sssplus'];
  const thresholds = [0, 500000, 600000, 700000, 750000, 800000, 900000,
    940000, 970000, 980000, 990000, 995000, 1000000, 1005000];

  function emptySchema(value) {
    if (Array.isArray(value)) return [];
    if (value && typeof value === 'object') {
      return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, emptySchema(item)]));
    }
    if (typeof value === 'string') return '';
    if (typeof value === 'number') return 0;
    if (typeof value === 'boolean') return false;
    return null;
  }

  function achievementValue(text) {
    const match = String(text).trim().match(/^(\d{1,3})(?:\.(\d{1,4}))?%?$/);
    if (!match) throw new Error(`Porcentaje inválido: ${text}`);
    const value = Number(match[1]) * 10000 + Number((match[2] || '').padEnd(4, '0'));
    if (value > 1010000) throw new Error(`Porcentaje fuera de rango: ${text}`);
    return value;
  }

  function convert(rows, catalog, template, userName) {
    if (!template?.userData || !Array.isArray(template.userMusicDetailList) || template.gameId !== 'SDEZ') {
      throw new Error('La plantilla no es una exportación AquaDX maimai2 (SDEZ).');
    }
    if (!String(userName || '').trim()) throw new Error('Falta el nombre del jugador.');
    const data = emptySchema(template);
    data.gameId = 'SDEZ';
    data.userData.userName = String(userName).trim();
    const report = { source: 'maimai DX NET', captured: rows.length, exported: 0,
      unmatched: [], ambiguous: [], missingDxScore: 0,
      unavailable: ['playCount', 'userPlaylogList', 'userOption', 'userExtend',
        'userCharacterList', 'userItemList', 'userMapList', 'rating and other profile totals'],
      notes: [
        'Exportación parcial: solo puntuaciones y nombre. No es una copia completa de la cuenta.',
        'Campos no disponibles usan 0, false, cadenas vacías o listas vacías según la plantilla.',
        'No se copian la identidad, historial, opciones ni estadísticas de la cuenta de la plantilla.',
        'La estructura se verifica localmente; la importación en AquaDX requiere una prueba independiente.',
      ] };
    const index = new Map();
    for (const song of catalog) {
      const key = `${normalize(song.title)}\0${song.type}`;
      if (!index.has(key)) index.set(key, []);
      if (!index.get(key).some(item => item.id === song.id)) index.get(key).push(song);
    }
    const seen = new Set();
    for (const row of rows) {
      if (!['STD', 'DX'].includes(row.type) || !Number.isInteger(row.difficulty)
        || row.difficulty < 0 || row.difficulty > 4) throw new Error(`Tipo/dificultad inválidos: ${row.title}`);
      const achievement = achievementValue(row.achievement);
      if (row.dxScore != null && (!Number.isSafeInteger(row.dxScore) || row.dxScore < 0)) {
        throw new Error(`DX score inválido: ${row.title}`);
      }
      if (!Object.hasOwn(comboCodes, row.combo) || !Object.hasOwn(syncCodes, row.sync)) {
        throw new Error(`Estado FC/FS desconocido: ${row.title}`);
      }
      let candidates = index.get(`${normalize(row.title)}\0${row.type}`) || [];
      if (candidates.length > 1 && row.genre) {
        const genre = normalize(row.genre).replace(/[＆&・]/g, '');
        const filtered = candidates.filter(song => normalize(song.genre).replace(/[＆&・]/g, '') === genre);
        if (filtered.length) candidates = filtered;
      }
      if (!candidates.length) { report.unmatched.push(row); continue; }
      if (candidates.length !== 1) {
        report.ambiguous.push({ ...row, candidates: candidates.map(song => song.id) });
        continue;
      }
      const musicId = candidates[0].id;
      const key = `${musicId}:${row.difficulty}`;
      if (seen.has(key)) throw new Error(`Registro duplicado: ${row.title}, dificultad ${row.difficulty}`);
      seen.add(key);
      if (row.dxScore == null) report.missingDxScore++;
      data.userMusicDetailList.push({ musicId, level: row.difficulty, achievement,
        deluxscoreMax: row.dxScore ?? 0, comboStatus: comboCodes[row.combo],
        syncStatus: syncCodes[row.sync], scoreRank: thresholds.findLastIndex(value => achievement >= value),
        playCount: 0, extNum1: 0 });
    }
    data.userMusicDetailList.sort((a, b) => a.musicId - b.musicId || a.level - b.level);
    report.exported = data.userMusicDetailList.length;
    return { data, report };
  }

  function parsePage(doc, difficulty) {
    const names = [...doc.querySelectorAll('.music_name_block')];
    if (!names.length) throw new Error('No se encontraron canciones. Sesión caducada o estructura de NET diferente.');
    const observations = names.map(name => {
      const row = name.closest('.w_450.m_15.p_r.f_0');
      if (!row) throw new Error(`No se reconoce la fila de ${name.textContent.trim()}`);
      let genre = '';
      for (let sibling = row.previousElementSibling; sibling; sibling = sibling.previousElementSibling) {
        if (sibling.classList.contains('screw_block')) { genre = sibling.textContent.trim(); break; }
      }
      return { title: name.textContent.trim(), rowId: row.id || '', genre,
        scores: [...row.querySelectorAll('.music_score_block')].map(item => item.textContent.trim()),
        images: [...row.querySelectorAll('img')].map(img => img.getAttribute('src') || '') };
    });
    return parseObservedRows(observations, difficulty);
  }

  // Same parser for live browser pages and saved, credential-free DOM observations.
  function parseObservedRows(observations, difficulty) {
    const rows = [];
    for (const observation of observations) {
      const { title, rowId, genre, scores, images: imagePaths } = observation;
      const scoreText = scores.find(text => /^\d+(?:\.\d+)?%$/.test(text));
      // NET also lists unplayed charts. They do not have a percentage.
      if (!scoreText) {
        if (scores.some(text => /%/.test(text))) throw new Error('Formato de porcentaje desconocido.');
        continue;
      }
      let type;
      if (/(?:^|_)sta_/.test(rowId) || imagePaths.some(path => /(?:music|chart)_standard\./.test(path))) type = 'STD';
      else if (/(?:^|_)dx_/.test(rowId) || imagePaths.some(path => /(?:music|chart)_(?:dx|deluxe)\./.test(path))) type = 'DX';
      else throw new Error(`No se reconoce STD/DX: ${title}`);
      const icons = imagePaths.map(path => path.match(/music_icon_([a-z]+)\.(?:png|webp)/i)?.[1]?.toLowerCase())
        .filter(Boolean).map(code => iconAliases[code] || code);
      const unknown = icons.filter(code => !['back', 'none', ...rankIcons, ...Object.keys(comboCodes), ...Object.keys(syncCodes)].includes(code));
      if (unknown.length) throw new Error(`Icono sin soporte: ${unknown.join(', ')}`);
      const dxElement = scores.find(text => /\d[\d,]*\s*\/\s*\d[\d,]*/.test(text));
      const dxMatch = dxElement?.match(/(\d[\d,]*)\s*\/\s*\d[\d,]*/);
      rows.push({ title, genre, type, difficulty, achievement: scoreText,
        dxScore: dxMatch ? Number(dxMatch[1].replace(/,/g, '')) : null,
        combo: icons.find(code => code && Object.hasOwn(comboCodes, code)) || '',
        sync: icons.find(code => code && Object.hasOwn(syncCodes, code)) || '' });
    }
    return rows;
  }
  function incrementalImport(data) {
    if (!Array.isArray(data?.userMusicDetailList) || !data.userMusicDetailList.length) {
      throw new Error('No hay récords para la importación incremental.');
    }
    // This branch is explicitly supported by AquaNet's ImportDataAction.svelte.
    return { userMusicList: [{ userMusicDetailList: data.userMusicDetailList.map(row => ({ ...row })) }] };
  }
  globalThis.MaimaiExport = { normalize, emptySchema, convert, parsePage, parseObservedRows, incrementalImport };
})();
