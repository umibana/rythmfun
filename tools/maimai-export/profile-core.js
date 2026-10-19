/* Shared browser/Node conversion engine. */
(() => {
const normalize = value => String(value ?? '').normalize('NFKC').replace(/\s+/gu, ' ').trim();
const integer = (value, name) => {
  if (!/^\d+$/.test(String(value))) throw new Error(`Valor no verificado para ${name}`);
  const number = Number(value);
  if (!Number.isSafeInteger(number)) throw new Error(`Valor fuera de rango para ${name}`);
  return number;
};

/** Merge verified NET observations into an explicit export of the SAME AquaDX account. */
function repairProfile(base, scores, research, metadata) {
  if (base?.gameId !== 'SDEZ' || !base.userData || !Array.isArray(scores?.userMusicDetailList)) {
    throw new Error('Se necesita una exportación AquaDX de base y una lista de récords.');
  }
  const profile = research?.profile;
  if (!profile?.userName || normalize(profile.userName) !== normalize(base.userData.userName)) {
    throw new Error('La cuenta NET no coincide con el nombre del perfil de base.');
  }
  const rating = integer(profile.rating, 'rating');
  const data = structuredClone(base);
  const report = { source: 'verified NET observations merged into explicit AquaDX base',
    applied: [], unmatched: [], ambiguous: [], preservedHistory: (base.userPlaylogList || []).length,
    notes: [
      'El importador de perfil completo de AquaDX reemplaza el perfil del servidor.',
      'Los datos no observados se conservan del archivo de base; no se rellenan con ceros.',
      'highestRating conserva el máximo entre el pico de la base y el rating actual; es un límite inferior del pico real de NET.',
      'No se inventan partidas ni fechas para hacer aparecer estadísticas en la web.',
      'La lista oficial B35/B15 de NET requiere Standard Course y no se extrajo.',
      'El historial reciente de NET, los rangos internos y el progreso de mapas se conservan como investigación; no se convierten aquí.',
      'Las colecciones incluyen únicamente objetos observados como adquiridos y con un ID local inequívoco.',
    ] };
  data.userData.userName = profile.userName;
  data.userData.playerRating = rating;
  data.userData.highestRating = Math.max(base.userData.highestRating || 0, rating);
  if (profile.totalPlayCount != null) data.userData.playCount = integer(profile.totalPlayCount, 'partidas acumuladas');
  report.applied.push('userData.userName', 'userData.playerRating', 'userData.highestRating');
  if (profile.totalPlayCount != null) report.applied.push('userData.playCount');

  const scoreMap = new Map((data.userMusicDetailList || []).map(row => [`${row.musicId}:${row.level}`, row]));
  for (const incoming of scores.userMusicDetailList) {
    const key = `${incoming.musicId}:${incoming.level}`;
    const previous = scoreMap.get(key);
    const merged = { ...previous, ...incoming };
    if (previous) for (const field of ['achievement', 'deluxscoreMax', 'comboStatus', 'scoreRank', 'playCount']) {
      if (previous[field] != null) merged[field] = Math.max(previous[field], incoming[field] ?? 0);
    }
    if (previous) {
      // SYNC (5) only means participation and ranks below Full Sync milestones.
      const syncOrder = [0, 5, 1, 2, 3, 4];
      if (syncOrder.indexOf(previous.syncStatus ?? 0) > syncOrder.indexOf(incoming.syncStatus ?? 0)) {
        merged.syncStatus = previous.syncStatus;
      }
      if (Object.hasOwn(previous, 'extNum1')) merged.extNum1 = previous.extNum1;
    }
    scoreMap.set(key, merged);
  }
  data.userMusicDetailList = [...scoreMap.values()].sort((a,b) => a.musicId-b.musicId || a.level-b.level);

  for (const option of research.gameOptions?.selects || []) {
    // Only properties already present in this game version's explicit base export.
    if (Object.hasOwn(data.userOption || {}, option.name)) {
      data.userOption[option.name] = integer(option.value, option.name);
      report.applied.push(`userOption.${option.name}`);
    }
  }
  report.optionsNotMapped = (research.gameOptions?.selects || [])
    .filter(option => !Object.hasOwn(data.userOption || {}, option.name)).map(option => option.name);

  function match(kind, observed) {
    let candidates = metadata.filter(item => item.kind === kind && normalize(item.name) === normalize(observed.name));
    const genre = observed.genre || observed.group;
    if (candidates.length > 1 && genre) {
      candidates = candidates.filter(item => normalize(item.genre) === normalize(genre));
    }
    if (candidates.length === 1) return candidates[0];
    const finding = { kind, name: observed.name, genre: observed.genre };
    if (candidates.length) report.ambiguous.push({ ...finding, ids: candidates.map(item=>item.id) });
    else report.unmatched.push(finding);
    return null;
  }
  const characters = new Map((data.userCharacterList || []).map(c=>[c.characterId,c]));
  const byImage = new Map();
  for (const page of research.characterLists || []) for (const observed of page.owned || []) {
    const found = match('character', observed);
    if (!found) continue;
    const previous = characters.get(found.id) || {};
    characters.set(found.id, { ...previous, characterId: found.id,
      level: integer(observed.level, 'nivel de personaje'), awakening: integer(observed.awakening, 'despertares') });
    byImage.set(observed.image, found.id);
  }
  data.userCharacterList = [...characters.values()].sort((a,b)=>a.characterId-b.characterId);
  const party = research.characterLists?.[0]?.party || [];
  if (party.length === 5 && party.every(member => byImage.has(member.image))) {
    data.userData.charaSlot = party.map(member=>byImage.get(member.image));
    report.applied.push('userData.charaSlot');
  }

  const items = new Map((data.userItemList || []).map(item=>[`${item.itemKind}:${item.itemId}`,item]));
  for (const [key,kind,itemKind,selectedField] of [
    ['icons','icon',3,'iconId'], ['nameplates','plate',1,'plateId'], ['frames','frame',11,'frameId'],
    ['titles','title',2,'titleId'], ['partners','partner',10,'partnerId'],
  ]) {
    const seen = new Set();
    for (const observed of research[key]?.items || []) {
      if (observed.locked || observed.group === 'ランダム' || observed.rarity === 'ランダム') continue;
      const found = match(kind, observed);
      if (!found) continue;
      const id = `${itemKind}:${found.id}`;
      if (!seen.has(id)) {
        const previous = items.get(id) || {};
        items.set(id, { ...previous, itemKind, itemId: found.id, stock: Math.max(previous.stock || 0, 1), isValid: true });
        seen.add(id);
      }
      if (observed.selected) {
        data.userData[selectedField] = found.id;
        if (!report.applied.includes(`userData.${selectedField}`)) report.applied.push(`userData.${selectedField}`);
      }
    }
  }
  data.userItemList = [...items.values()].sort((a,b)=>a.itemKind-b.itemKind || a.itemId-b.itemId);
  report.totalScoreRecords = data.userMusicDetailList.length;
  report.netScoreRecords = scores.userMusicDetailList.length;
  report.baselineScoreRecords = base.userMusicDetailList?.length || 0;
  report.characters = data.userCharacterList.length;
  report.items = data.userItemList.length;
  return { data, report };
}

Object.assign(globalThis.MaimaiExport, { repairProfile });
})();
