import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

const source = await readFile(new URL('../src/js/platform.js', import.meta.url), 'utf8');
const fresh = () => import(`data:text/javascript;base64,${Buffer.from(source).toString('base64')}#${Math.random()}`);

test('cabinet toolbar reaches fullscreen and music, skips unavailable controls, and backs out', async () => {
  const originalDocument = globalThis.document;
  const clicks = [];
  const make = name => ({disabled:false, dataset:{}, getClientRects:()=>[1],
    focus(){document.activeElement=this;}, blur(){document.activeElement=null;}, click(){clicks.push(name);}});
  const home=make('home'), fullscreen=make('fullscreen'), pause=make('pause'), next=make('next');
  next.disabled=true;
  globalThis.document={activeElement:null,querySelectorAll:()=>[home,fullscreen,pause,next],querySelector:()=>home};
  try {
    const p=await fresh();
    p.toolbarAction('enter'); assert.equal(document.activeElement,home);
    p.toolbarAction('right'); assert.equal(document.activeElement,fullscreen);
    p.toolbarAction('confirm'); assert.deepEqual(clicks,['fullscreen']);
    p.toolbarAction('right'); p.toolbarAction('confirm'); assert.deepEqual(clicks,['fullscreen','pause']);
    p.toolbarAction('right'); assert.equal(document.activeElement,home);
    p.toolbarAction('left'); assert.equal(document.activeElement,pause);
    pause.disabled=true; p.toolbarAction('confirm'); assert.deepEqual(clicks,['fullscreen','pause']);
    assert.equal(p.toolbarAction('back'),false); assert.equal(document.activeElement,null);
  } finally {globalThis.document=originalDocument;}
});

test('controller navigates settings and edits calibration without leaving a range trapped', async () => {
  const originalDocument = globalThis.document;
  const events = [];
  const button = { disabled: false, dataset: {}, getClientRects: () => [1],
    focus() { document.activeElement = this; }, blur() { document.activeElement = null; }, scrollIntoView() {}, click() { events.push('click'); } };
  const range = { ...button, type: 'range', value: '75', min: '50', max: '100', step: '1',
    dataset: {}, dispatchEvent(e) { events.push(e.type); } };
  globalThis.document = { activeElement: null, querySelectorAll: () => [button, range] };
  try {
    const platform = await fresh();
    assert.equal(platform.settingsAction('right'), true);
    assert.equal(document.activeElement, button);
    platform.settingsAction('confirm');
    assert.deepEqual(events, ['click']);
    platform.settingsAction('right');
    assert.equal(document.activeElement, range);
    platform.settingsAction('confirm');
    platform.settingsAction('left');
    assert.equal(range.value, '74');
    assert.deepEqual(events, ['click', 'input', 'change']);
    assert.equal(platform.settingsAction('back'), true); // leave edit mode before leaving Settings
    assert.equal(platform.settingsAction('back'), false);
    assert.equal(document.activeElement, null);
    platform.settingsAction('left');
    assert.equal(document.activeElement, button);
  } finally { globalThis.document = originalDocument; }
});

test('native controller opens without WebHID and dispatches its snapshot', async () => {
  const originalInterval = globalThis.setInterval;
  const originalWindow = globalThis.window;
  const originalNavigator = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
  let poll;
  const device = { vendorId: 0x0e8f, productId: 0x1231, name: 'TASOLLER PLUS' };
  let snapshot = { device, raw: [68, 66, 84, 0, ...Array(32).fill(0)], actions: ['left'], status: 'Conectado' };
  const actions = [], devices = [], reports = [], statuses = [];
  globalThis.setInterval = fn => { poll = fn; return 1; };
  globalThis.window = { __TAURI__: { core: { invoke: async command => {
    assert.equal(command, 'controller_snapshot');
    return snapshot;
  } } } };
  Object.defineProperty(globalThis, 'navigator', { value: {}, configurable: true });
  try {
    const platform = await fresh();
    assert.deepEqual(await platform.hidOpen(false, (...r) => reports.push(r), a => actions.push(a),
      d => devices.push(d), s => statuses.push(s)), device);
    assert.deepEqual(actions, ['left']);
    assert.equal(reports[0][0], 0x0e8f);
    assert.deepEqual([...reports[0][3]], snapshot.raw);
    assert.equal(typeof poll, 'function');
    snapshot = { device: null, raw: [], actions: [], status: 'Desconectado' };
    await poll();
    assert.equal(devices.at(-1), null);
    assert.equal(statuses.at(-1), 'Desconectado');
  } finally {
    globalThis.setInterval = originalInterval;
    globalThis.window = originalWindow;
    if (originalNavigator) Object.defineProperty(globalThis, 'navigator', originalNavigator);
    else delete globalThis.navigator;
  }
});

test('native IO4 and TASOLLER identities and reports coexist without mixing their bytes', async () => {
  const originalInterval = globalThis.setInterval;
  const originalWindow = globalThis.window;
  const ndx = { vendorId: 0x0ca3, productId: 0x21, name: 'NoronDX IO4' };
  const tasoller = { vendorId: 0x0e8f, productId: 0x1231, name: 'TASOLLER PLUS' };
  const reports = [], devices = [], actions = [];
  const snapshot = { device: ndx, devices: [ndx, tasoller], raw: [99], status: 'Conectados',
    reports: [{ device: ndx, raw: [1, 2] }, { device: tasoller, raw: [68, 66, 84] }], actions: ['confirm'] };
  globalThis.setInterval = () => 1;
  globalThis.window = { __TAURI__: { core: { invoke: async () => snapshot } } };
  try {
    const platform = await fresh();
    await platform.hidOpen(false, (...r) => reports.push(r), a => actions.push(a), d => devices.push(d), () => {});
    assert.deepEqual(devices.at(-1), [ndx, tasoller]);
    assert.deepEqual(reports.map(r => [r[0], [...r[3]]]), [[0x0ca3, [1, 2]], [0x0e8f, [68, 66, 84]]]);
    assert.deepEqual(actions, ['confirm']);
  } finally {
    globalThis.setInterval = originalInterval;
    globalThis.window = originalWindow;
  }
});

test('WebHID reports an open failure instead of a false connection', async () => {
  const originalNavigator = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
  const originalWindow = globalThis.window;
  globalThis.window = {};
  const device = { vendorId: 0x5f73, productId: 0x10, productName: 'Yuancon',
    opened: false, open: async () => { throw new Error('ocupado'); } };
  Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { hid: {
    addEventListener() {}, getDevices: async () => [device], requestDevice: async () => [device],
  } } });
  try {
    const platform = await fresh();
    await assert.rejects(platform.hidOpen(true, () => {}, () => {}, () => {}, () => {}), /ocupado/);
  } finally {
    globalThis.window = originalWindow;
    if (originalNavigator) Object.defineProperty(globalThis, 'navigator', originalNavigator);
    else delete globalThis.navigator;
  }
});

test('WebHID preserves other controllers on disconnect and restores reconnected identities', async () => {
  const originalNavigator = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
  const originalWindow = globalThis.window;
  const listeners = {}, snapshots = [];
  const makeDevice = productId => ({ vendorId: 0x5f73, productId, productName: `Yuancon ${productId}`,
    opened: true, addEventListener() {} });
  const first = makeDevice(0x10), second = makeDevice(0x11);
  globalThis.window = {};
  Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { hid: {
    addEventListener(event, fn) { listeners[event] = fn; }, getDevices: async () => [first, second],
  } } });
  try {
    const platform = await fresh();
    await platform.hidOpen(false, () => {}, () => {}, d => snapshots.push(d), () => {});
    assert.deepEqual(snapshots.at(-1).map(d => d.productId), [0x10, 0x11]);
    listeners.disconnect({ device: first });
    assert.deepEqual(snapshots.at(-1).map(d => d.productId), [0x11]);
    listeners.connect({ device: first });
    assert.deepEqual(snapshots.at(-1).map(d => d.productId).sort(), [0x10, 0x11]);
  } finally {
    globalThis.window = originalWindow;
    if (originalNavigator) Object.defineProperty(globalThis, 'navigator', originalNavigator);
    else delete globalThis.navigator;
  }
});

test('cabinet Back returns from the game editor before leaving Settings', async () => {
  const originalDocument = globalThis.document;
  let returned = false;
  const back = { click() { returned = true; }, disabled: false, getClientRects: () => [1] };
  globalThis.document = { activeElement: null, querySelectorAll: () => [],
    querySelector: selector => selector === '.settings .game-editor-back' ? back : null };
  try {
    const platform = await fresh();
    assert.equal(platform.settingsAction('back'), true);
    assert.equal(returned, true);
  } finally { globalThis.document = originalDocument; }
});
