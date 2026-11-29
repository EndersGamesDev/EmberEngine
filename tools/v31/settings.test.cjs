/* Emitted settings/startup regression checks; no browser, DOM input or GPU.
 * Run after the TypeScript gate: node --experimental-vm-modules tools/v31/settings.test.cjs
 * The doubles deliberately keep one stateful handler sequence, explicit
 * Promise turns, a controllable monotonic clock with manual timers, and stopped
 * events on one target. PointerEvent
 * and MouseEvent are siblings here (unlike the browser); tests assert the
 * resulting window capture behavior, not browser event propagation. The
 * module-link rejection pins that the emitted settings file has no imports.
 * If these properties change, re-drive every ladder row before trusting counts.
 */
'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const started = performance.now();
const pageRoot = path.resolve(__dirname, '../../web/games/arena/v31');
const html = fs.readFileSync(path.join(pageRoot, 'index.html'), 'utf8');
const emittedRoot = path.resolve(__dirname, '../../target/web-generated/js/games/arena/v31');
const mainCode = fs.readFileSync(path.join(emittedRoot, 'main.js'), 'utf8');
const previousSettings = require(path.resolve(pageRoot, '../v30/settings.js'));
if (!vm.SourceTextModule) {
  throw new Error('Run with node --experimental-vm-modules tools/v31/settings.test.cjs');
}

async function run() {
const generated = await import(pathToFileURL(path.join(emittedRoot, 'settings.js')).href);
const settings = { ...generated.settings, ...generated.hud };
let checks = 0;
const check = fn => { fn(); checks++; };
const base = settings.defaults();
check(() => assert.equal(settings.ACTIONS.length, 22));
check(() => assert.deepEqual(settings.validateConfig(base), base));
check(() => assert.deepEqual(base.bindings.sprint, ['ShiftLeft', 'ShiftRight']));
check(() => assert.deepEqual(base.bindings.melee, ['KeyE']));
for (const key of ['KeyZ', 'Digit0', 'Space', 'Tab', 'ShiftRight', 'ArrowUp', 'Mouse0', 'Mouse1', 'Mouse2']) {
  check(() => assert(settings.allowedCode(key)));
}
for (const key of ['Escape', 'Enter', 'ControlLeft', 'AltLeft', 'MetaLeft', 'F1', 'F11', 'Mouse3', 'KeyAA', '']) {
  check(() => assert(!settings.allowedCode(key)));
}
for (const value of [NaN, Infinity, -Infinity, 0, 3.01, '1']) {
  check(() => assert.throws(() => settings.validateConfig({ ...base, sensitivity: value })));
}
for (const action of settings.ACTIONS) {
  check(() => {
    const changed = settings.rebind(base, action.id, 'KeyZ');
    assert.deepEqual(changed.bindings[action.id], ['KeyZ']);
    assert.deepEqual(base, settings.defaults(), 'rebinding must not mutate the prior config');
  });
}
check(() => assert.throws(() => settings.rebind(base, 'fire', 'KeyW'), /already used/));
check(() => assert.throws(() => settings.rebind(base, 'unknown', 'KeyZ'), /Unknown/));
check(() => assert.throws(() => settings.rebind(base, 'fire', 'Escape'), /reserved/));
check(() => assert.deepEqual(settings.rebind(base, 'fire', 'Mouse1').bindings.fire, ['Mouse1']));
for (const codes of [[], ['KeyZ', 'KeyZ'], ['KeyZ', 'KeyX', 'KeyV'], ['Escape']]) {
  check(() => assert.throws(() => settings.validateConfig({ ...base, bindings: { ...base.bindings, fire: codes } })));
}
check(() => assert.throws(() => settings.validateConfig({ ...base, bindings: { ...base.bindings, unknown: ['KeyZ'] } })));
for (let slot = 1; slot <= 9; slot++) {
  check(() => assert.deepEqual(base.bindings[`slot${slot}`], [`Digit${slot}`]));
}
check(() => assert.throws(() => settings.rebind(base, 'fire', 'Digit1'), /already used/));
check(() => assert.notEqual(settings.STORAGE_KEY, settings.LEGACY_STORAGE_KEY, 'new preferences must not break frozen versions'));
check(() => {
  assert.equal(settings.STORAGE_KEY, previousSettings.STORAGE_KEY, 'v30 and v31 use the same unchanged preferences schema');
  assert.deepEqual(settings.defaults(), previousSettings.defaults());
  const customized = previousSettings.rebind({ ...previousSettings.defaults(), sensitivity: 1.45 }, 'slot8', 'KeyZ');
  assert.deepEqual(settings.validateConfig(customized), customized, 'v30 slot8 remapping and sensitivity are preserved exactly');
});
const legacy = { version: 1, sensitivity: 1.65, bindings: Object.fromEntries(Object.entries(base.bindings).filter(([id]) => !id.startsWith('slot'))) };
check(() => {
  const migrated = settings.migrateLegacy(legacy);
  assert.equal(migrated.adjusted, false);
  assert.deepEqual(migrated.config, { ...base, sensitivity: 1.65 });
});
check(() => {
  const original = JSON.parse(JSON.stringify(legacy));
  original.bindings.fire = ['Digit1']; original.bindings.ads = ['Digit0'];
  const before = JSON.stringify(original);
  const migrated = settings.migrateLegacy(original);
  assert.equal(migrated.adjusted, true);
  assert.deepEqual(migrated.config.bindings.fire, ['Digit1']);
  assert.deepEqual(migrated.config.bindings.ads, ['Digit0']);
  assert.deepEqual(migrated.config.bindings.slot2, ['Digit2']);
  assert.notEqual(migrated.config.bindings.slot1[0], 'Digit1');
  assert.equal(JSON.stringify(original), before, 'legacy data is never mutated');
  assert.deepEqual(settings.validateConfig(migrated.config), migrated.config);
});
for (const invalid of [null, {}, { ...legacy, version: 2 }, { ...legacy, sensitivity: 99 }, { ...legacy, bindings: { ...legacy.bindings, fire: ['KeyW'] } }]) {
  check(() => assert.throws(() => settings.migrateLegacy(invalid)));
}

// HUD math is pure and authority driven, including malformed telemetry.
const snapshot = {
  visible: true, alive: true, hp: 5, max_hp: 5, weapon: 3,
  magazine: 17, reserve: 60, reload_remaining: 1.2, reload_duration: 2.4,
  slots: [1, 2, 3, 4, 5, 6, 7, 8, 0], selected_slot: 3,
};
check(() => assert.equal(settings.normalizeHud(snapshot).reload_progress, 50));
check(() => assert.deepEqual(settings.normalizeHud(JSON.stringify(snapshot)), settings.normalizeHud(snapshot)));
for (const invalid of ['{', null, [], 1, undefined]) check(() => assert.equal(settings.normalizeHud(invalid), null));
check(() => {
  const sanitized = settings.normalizeHud({ ...snapshot, hp: 99, magazine: -5, reserve: Infinity, reload_remaining: NaN, selected_slot: 9 });
  assert.equal(sanitized.hp, 5); assert.equal(sanitized.magazine, 0); assert.equal(sanitized.reserve, 0);
  assert.equal(sanitized.reload_remaining, 0); assert.equal(sanitized.selected_slot, 0);
});
check(() => {
  const dead = settings.normalizeHud({ ...snapshot, alive: false });
  assert.equal(dead.hp, 0); assert.equal(dead.reload_remaining, 0);
});
check(() => assert.equal(settings.normalizeHud({ ...snapshot, reserve: null }).reserve, null));
check(() => assert.equal(settings.normalizeHud({ ...snapshot, reload_duration: 0 }).reload_remaining, 0));
check(() => assert.equal(settings.normalizeHud({ ...snapshot, reload_remaining: 900 }).reload_progress, 0));
check(() => assert.deepEqual(settings.WEAPONS.map(weapon => weapon.name), ['Empty', 'Sidearm', 'Vityaz', 'AK-47', 'M4', 'Revolver', 'Sniper', 'RPG-7', 'Breach-12']));
check(() => {
  const shotgun = settings.normalizeHud({ ...snapshot, weapon: 8, magazine: 5, reserve: 24, selected_slot: 8, reload_remaining: 1.4, reload_duration: 2.8 });
  assert.equal(shotgun.weapon, 8); assert.equal(shotgun.selected_slot, 8);
  assert.equal(shotgun.magazine, 5); assert.equal(shotgun.reserve, 24); assert.equal(shotgun.reload_progress, 50);
  assert.equal(settings.normalizeHud({ ...snapshot, weapon: 9, slots: [1, 0, 0, 0, 0, 0, 0, 8, 9], selected_slot: 9 }).selected_slot, 0);
});

// Execute the actual DOM renderer against a small DOM stand-in. This does not
// claim browser layout, input, GPU or real fullscreen verification.
class Element {
  constructor() { this.textContent = ''; this.hidden = false; this.attrs = new Map(); this.style = {}; this.children = []; }
  append(...children) { this.children.push(...children); }
  getAttribute(name) { return this.attrs.has(name) ? this.attrs.get(name) : null; }
  setAttribute(name, value) { this.attrs.set(name, String(value)); }
}
const ids = ['killshot-hud', 'killshot-slots', 'killshot-reload', ...['life', 'life-max', 'life-state', 'weapon', 'ammo', 'reserve', 'reload-time', 'reload-ring'].map(name => `ks-${name}`)];
const nodes = new Map(ids.map(id => [id, new Element()]));
const fakeDocument = { getElementById: id => nodes.get(id), createElement: () => new Element() };
const renderHud = settings.createHudRenderer(fakeDocument, () => ({ slot3: ['KeyZ'] }));
check(() => assert.equal(nodes.get('killshot-slots').children.length, 9));
check(() => {
  assert.equal(renderHud(snapshot), true);
  assert.equal(nodes.get('killshot-hud').hidden, false);
  assert.equal(nodes.get('ks-ammo').textContent, '17');
  assert.equal(nodes.get('ks-reserve').textContent, '60');
  assert.equal(nodes.get('ks-life').textContent, '5');
  assert.equal(nodes.get('ks-reload-time').textContent, '1.2');
  assert.equal(nodes.get('ks-reload-ring').style.strokeDashoffset, '50');
  assert.equal(nodes.get('killshot-reload').getAttribute('aria-valuenow'), '50');
  const third = nodes.get('killshot-slots').children[2];
  assert.equal(third.children[0].textContent, 'Z');
  assert.equal(third.getAttribute('data-selected'), 'true');
  assert.equal(third.children[1].textContent, 'AK-47');
});
for (let weapon = 1; weapon <= 8; weapon++) {
  check(() => {
    renderHud({ ...snapshot, weapon, selected_slot: weapon, reload_remaining: 0 });
    assert.equal(nodes.get('ks-weapon').textContent, settings.WEAPONS[weapon].name.toUpperCase());
    assert.equal(nodes.get('killshot-reload').hidden, true);
  });
}
check(() => {
  renderHud({ ...snapshot, hp: 1, magazine: 0, reserve: null });
  assert.equal(nodes.get('killshot-hud').getAttribute('data-low-life'), 'true');
  assert.equal(nodes.get('killshot-hud').getAttribute('data-empty'), 'true');
  assert.equal(nodes.get('ks-reserve').textContent, '∞');
});
check(() => {
  renderHud({ ...snapshot, alive: false });
  assert.equal(nodes.get('killshot-reload').hidden, true);
  assert.equal(nodes.get('ks-life-state').textContent, 'RESPAWNING');
});
check(() => { renderHud({ ...snapshot, visible: false }); assert.equal(nodes.get('killshot-hud').hidden, true); });
check(() => { assert.equal(renderHud('{'), false); assert.equal(nodes.get('killshot-hud').hidden, true); });
check(() => assert.equal(settings.createHudRenderer({ getElementById: () => null })(snapshot), false));

// Parse the real page without executing imports, creating a DOM, or starting WASM.
for (const match of html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/g)) {
  if (!/\bsrc=/.test(match[1])) {
    check(() => /type="module"/.test(match[1]) ? new vm.SourceTextModule(match[2]) : new vm.Script(match[2]));
  }
}
check(() => {
  assert.match(html, /<script type="module">import '\.\/main\.js\?v=1';<\/script>/);
  assert.equal((html.match(/<script\b/g) || []).length, 1);
  assert.match(mainCode, /settings\.js\?v=1/);
  assert.match(mainCode, /rumble\.js\?v=1/);
  assert.match(mainCode, /settingsLoad\s*=.*import\(settingsSpecifier\)/);
  assert.match(mainCode, /loaderLoad\s*=.*import\(loaderSpecifier\)/);
  assert.match(mainCode, /await Promise\.allSettled\(\[settingsLoad, loaderLoad\]\)/);
  assert(mainCode.indexOf('await Promise.allSettled') < mainCode.indexOf('await emberLoad('),
    'settings import must settle before wasm starts');
});
check(() => assert(!/3 HP|[♥❤]/.test(html)));
check(() => assert.match(html, /<title>Killshot · Ember<\/title>/));
check(() => assert.match(html, /id="release-version"[^>]*>Version …<\/small>/));
check(() => assert.match(html, /#killshot-hud \{[^}]*pointer-events: none/));
check(() => assert.match(html, /id="killshot-hud" hidden/));
check(() => assert.match(html, /prefers-reduced-motion:reduce/));
check(() => assert.match(html, /id="lobby-loadout"/));
check(() => assert.match(html, /id="lobby-starting-weapon" disabled/));
check(() => assert.match(html, /<option value="8">Breach-12 · Shotgun<\/option>/));
check(() => assert(!/<option value="9">/.test(html)));

// Execute the actual page's storage/account functions, not an implementation
// copied into the fixture. The DOM rendering and network phases are excluded.
function sourceBetween(start, end) {
  const first = mainCode.indexOf(start);
  const last = mainCode.indexOf(end, first + start.length);
  assert(first >= 0 && last > first, `page fixture boundaries missing: ${start}`);
  return mainCode.slice(first, last);
}
const accountCode = sourceBetween('const isRecord', 'const lobbyFrom')
  + sourceBetween('const ACCT_KEY', 'function renderAccount')
  + '\nglobalThis.test = { getAccount, readStorage, writeStorage };';
function fresh(storage, getterThrows = false) {
  const context = { crypto: { randomUUID: () => 'visit-id' } };
  if (getterThrows) {
    Object.defineProperty(context, 'localStorage', { get() { throw Error('denied'); } });
  } else {
    context.localStorage = storage;
  }
  vm.createContext(context);
  vm.runInContext(accountCode, context);
  return context;
}

let ctx = fresh(null, true);
check(() => assert.equal(ctx.test.getAccount().id, 'visit-id'));
check(() => assert.equal(ctx.test.getAccount(), ctx.test.getAccount()));
check(() => assert.equal(ctx.test.readStorage('ember-server-url-manual'), null));
check(() => assert.doesNotThrow(() => ctx.test.writeStorage('ember-account', 'x')));
check(() => {
  ctx.test.getAccount().handle = 'renamed';
  assert.equal(ctx.test.getAccount().handle, 'renamed');
});

ctx = fresh({ getItem() { throw Error('read denied'); }, setItem() { throw Error('write denied'); } });
check(() => assert.equal(ctx.test.getAccount(), ctx.test.getAccount()));
const writes = [];
ctx = fresh({
  getItem() { return JSON.stringify({ handle: 'existing', id: 'saved-id' }); },
  setItem(key, value) { writes.push([key, value]); },
});
check(() => assert.equal(ctx.test.getAccount().handle, 'existing'));
check(() => assert.equal(writes.length, 0, 'reading an existing account must not overwrite it'));

ctx = fresh({
  getItem() { return JSON.stringify({ handle: 'existing', id: 'saved-id' }); },
  setItem() { throw Error('quota'); },
});
check(() => {
  const account = ctx.test.getAccount();
  account.handle = 'new-name';
  ctx.test.writeStorage('ember-account', JSON.stringify(account));
  assert.equal(ctx.test.getAccount().handle, 'new-name', 'failed persistence must not undo the rename');
});

ctx = fresh({ getItem() { return '{bad-json'; }, setItem(key, value) { writes.push([key, value]); } });
check(() => assert.equal(ctx.test.getAccount().id, 'visit-id'));
check(() => assert.deepEqual(writes.map(([key]) => key), ['ember-account'], 'no new storage keys'));

const overrideCode = sourceBetween('const overridden', 'const ember = await emberLoad')
  + '\nglobalThis.overrideResult = overridden;';
ctx = fresh(null, true);
vm.runInContext(overrideCode, ctx);
check(() => assert.equal(ctx.overrideResult, ''));

const pendingCode = sourceBetween('let pending = null;', 'if (pending && pending.lobby && pending.ws)');
check(() => assert.doesNotThrow(() => vm.runInNewContext(pendingCode, {
  sessionStorage: { getItem() { throw Error('denied'); }, removeItem() { throw Error('denied'); } },
})));
check(() => assert.doesNotThrow(() => vm.runInNewContext(pendingCode, {})));

await exerciseLadder(path.join(emittedRoot, 'settings.js'), check);
assert.equal(checks, 181, 'the emitted Arena regression check count is pinned');

console.log(JSON.stringify({
  passed: true, checks,
  elapsed_ms: Math.round((performance.now() - started) * 1000) / 1000,
  scope: 'Config/migration, HUD and live Arena ladder handlers with DOM doubles, inline syntax and storage/account startup; no real browser/GPU execution',
}));
}

async function exerciseLadder(sourcePath, check) {
  const source = fs.readFileSync(sourcePath, 'utf8');
  const actions = [];
  const timers = [];
  let clockMs = 10000;
  const nodes = new Map();
  class FakeNode {
    constructor() { this.parent = null; this.children = []; this.listeners = new Map(); }
    append(...children) { for (const child of children) { child.parent = this; this.children.push(child); } }
    addEventListener(type, listener) { this.listeners.set(type, [...(this.listeners.get(type) || []), listener]); }
    dispatch(type, fields = {}) {
      const EventClass = type.startsWith('key') ? FakeKeyboardEvent
        : type.startsWith('pointer') ? FakePointerEvent : FakeMouseEvent;
      const event = new EventClass(type, this, fields);
      for (const listener of this.listeners.get(type) || []) { listener(event); if (event.stopped) break; }
      return event;
    }
    contains(node) { for (let current = node; current; current = current.parent) if (current === this) return true; return false; }
    closest(selector) { return selector.split(', ').some(part => part === `#${this.id}`) ? this : null; }
  }
  class FakeElement extends FakeNode {
    constructor() {
      super(); this.id = ''; this.hidden = false; this.open = false; this.value = '1'; this.textContent = '';
      this.attrs = new Map(); this.style = {}; this.classList = { toggle() {} };
    }
    setAttribute(name, value) { this.attrs.set(name, String(value)); }
    getAttribute(name) { return this.attrs.get(name) ?? null; }
    focus(options) { this.focusOptions = options; document.activeElement = this; }
    showModal() { this.open = true; }
    close() { this.open = false; }
    set innerHTML(value) {
      this.markup = value;
      for (const match of value.matchAll(/<([a-z][\w-]*)\b[^>]*\bid="([^"]+)"/g)) {
        const element = createElement(match[1]); element.id = match[2]; element.parent = this; nodes.set(element.id, element);
      }
    }
  }
  class FakeButton extends FakeElement {}
  class FakeInput extends FakeElement { constructor() { super(); this.type = 'text'; } }
  class FakeCanvas extends FakeElement {
    requestPointerLock() {
      actions.push('capture');
      if (this.refuse) return Promise.reject(Error('denied'));
      if (this.defer) {
        this.defer = false;
        return new Promise(resolve => { this.complete = () => { document.pointerLockElement = this; document.dispatch('pointerlockchange'); resolve(); }; });
      }
      document.pointerLockElement = this; document.dispatch('pointerlockchange');
      return Promise.resolve();
    }
  }
  class FakeEvent {
    constructor(type, target, fields) { Object.assign(this, { type, target, button: 0, pointerType: 'mouse', code: '', repeat: false, isComposing: false }, fields); this.stopped = false; this.prevented = false; }
    stopImmediatePropagation() { this.stopped = true; }
    preventDefault() { this.prevented = true; }
  }
  class FakeKeyboardEvent extends FakeEvent {}
  class FakePointerEvent extends FakeEvent {}
  class FakeMouseEvent extends FakeEvent {}
  const createElement = tag => tag === 'button' ? new FakeButton()
    : tag === 'input' ? new FakeInput() : tag === 'canvas' ? new FakeCanvas() : new FakeElement();
  const document = new FakeNode();
  document.head = new FakeElement(); document.body = new FakeElement();
  document.documentElement = new FakeElement(); document.activeElement = document.body;
  document.hidden = false; document.fullscreenElement = null; document.pointerLockElement = null;
  document.fullscreenEnabled = true; document.focused = true; document.hasFocus = () => document.focused;
  document.createElement = createElement;
  document.getElementById = id => nodes.get(id) || null;
  document.querySelector = selector => selector === '#ember-root canvas' ? canvas : null;
  document.exitPointerLock = () => {
    actions.push('release');
    if (document.deferRelease) {
      document.deferRelease = false;
      document.finishRelease = () => { document.pointerLockElement = null; document.dispatch('pointerlockchange'); };
      return;
    }
    document.pointerLockElement = null; document.dispatch('pointerlockchange');
  };
  document.exitFullscreen = () => {
    actions.push('exit-fullscreen');
    if (document.deferExit) {
      document.deferExit = false;
      return new Promise(resolve => { document.finishExit = () => { document.fullscreenElement = null; document.dispatch('fullscreenchange'); resolve(); }; });
    }
    document.fullscreenElement = null; document.dispatch('fullscreenchange');
    return Promise.resolve();
  };
  document.documentElement.requestFullscreen = () => {
    actions.push('enter-fullscreen');
    if (document.refuseFullscreen) return Promise.reject(Error('fullscreen denied'));
    const grant = () => {
      if (document.dropLockOnEnter && document.pointerLockElement) {
        document.pointerLockElement = null; document.dispatch('pointerlockchange');
      }
      document.fullscreenElement = document.documentElement; document.dispatch('fullscreenchange');
    };
    if (document.deferFullscreen) {
      document.deferFullscreen = false;
      return new Promise(resolve => { document.finishEnter = () => {
        grant(); resolve();
      }; });
    }
    grant();
    return Promise.resolve();
  };
  const media = new FakeNode(); media.matches = false;
  const browser = new FakeNode();
  browser.document = document; browser.localStorage = { getItem: () => null, setItem() {} };
  browser.matchMedia = () => media; browser.requestAnimationFrame = callback => callback();
  browser.performance = { now: () => clockMs };
  browser.setTimeout = (callback, delay = 0) => { timers.push({ callback, delay, at: clockMs + delay }); return timers.length; };
  const canvas = new FakeCanvas(); canvas.id = 'canvas';
  for (const id of ['ember-root', 'btn-settings', 'btn-game-settings', 'btn-fullscreen', 'pointer-prompt']) {
    const element = id.startsWith('btn-') ? new FakeButton() : new FakeElement();
    element.id = id; nodes.set(id, element);
  }
  const context = vm.createContext({ window: browser, document, Node: FakeNode, Element: FakeElement,
    HTMLElement: FakeElement, HTMLButtonElement: FakeButton, HTMLInputElement: FakeInput,
    HTMLCanvasElement: FakeCanvas, KeyboardEvent: FakeKeyboardEvent,
    PointerEvent: FakePointerEvent, MouseEvent: FakeMouseEvent,
    MutationObserver: class { observe() {} }, console });
  const module = new vm.SourceTextModule(source, { context });
  await module.link(() => { throw Error('Arena settings gained an unexpected module import'); });
  await module.evaluate();
  const dialog = document.body.children.find(element => element.id === 'arena-settings');
  const prompt = nodes.get('pointer-prompt');
  const key = (type, fields = {}) => browser.dispatch(type, { code: 'Escape', ...fields });
  const press = () => { key('keydown'); key('keyup'); };
  const flushTimers = (through = 0) => {
    for (const timer of timers.splice(0)) {
      if (timer.delay <= through) timer.callback();
      else timers.push(timer);
    }
  };
  const elapse = ms => {
    const end = clockMs + ms;
    while (true) {
      const index = timers.findIndex(timer => timer.at <= end);
      if (index < 0) break;
      const [timer] = timers.splice(index, 1);
      clockMs = Math.max(clockMs, timer.at);
      timer.callback();
    }
    clockMs = end;
  };

  check(() => { browser.emberArenaSettingsUI.setPlaying(true); assert.equal(dialog.open, true); assert.equal(browser.__emberInputPaused, true); });
  check(() => {
    nodes.get('settings-resume').dispatch('click');
    assert.equal(dialog.open, false); assert.equal(browser.__emberInputPaused, false);
    assert.equal(document.pointerLockElement, null); assert.match(prompt.textContent, /Mouse free/);
  });
  check(() => {
    document.activeElement = nodes.get('btn-fullscreen');
    browser.dispatch('pointerdown', { target: canvas }); browser.dispatch('pointerup', { target: canvas }); flushTimers();
    assert.equal(document.activeElement, canvas, 'capture focuses canvas even after a fullscreen button click');
    assert.equal(canvas.focusOptions?.preventScroll, true);
    assert.equal(browser.__emberPointerLockOwned, true);
    document.fullscreenElement = document.documentElement;
    actions.length = 0; press();
    assert.deepEqual(actions, ['exit-fullscreen']); assert.equal(document.pointerLockElement, canvas); assert.equal(dialog.open, false);
    press(); assert.deepEqual(actions, ['exit-fullscreen', 'release']); assert.equal(dialog.open, false);
    press(); assert.equal(dialog.open, true); assert.equal(browser.__emberInputPaused, true);
    press(); assert.equal(dialog.open, false); assert.equal(browser.__emberInputPaused, false);
  });
  check(() => {
    document.fullscreenElement = document.documentElement; actions.length = 0;
    press(); assert.deepEqual(actions, ['exit-fullscreen']);
    assert.equal(dialog.open, false); assert.equal(document.pointerLockElement, null);
  });
  check(() => {
    document.fullscreenElement = document.documentElement; document.deferExit = true; actions.length = 0;
    press(); press();
    assert.deepEqual(actions, ['exit-fullscreen'], 'a pending exit is not requested twice');
    assert.equal(dialog.open, false); assert.equal(document.fullscreenElement, document.documentElement);
    document.finishExit(); press(); assert.equal(dialog.open, true); press();
  });
  nodes.get('btn-fullscreen').dispatch('click');
  await Promise.resolve();
  flushTimers(1200);
  check(() => {
    assert.equal(document.fullscreenElement, document.documentElement, 'the page button enters DOM fullscreen');
    actions.length = 0; press();
    assert.deepEqual(actions, ['exit-fullscreen']); assert.equal(dialog.open, false);
  });
  check(() => {
    browser.dispatch('pointerdown', { target: canvas }); browser.dispatch('pointerup', { target: canvas }); flushTimers();
    document.pointerLockElement = null; document.dispatch('pointerlockchange');
    assert.equal(dialog.open, false); assert.match(prompt.textContent, /Mouse free/);
  });
  check(() => {
    const before = actions.length;
    key('keydown', { isTrusted: false });
    assert.equal(actions.length, before); assert.equal(dialog.open, true,
      'the page handles generated Escape events used by browser tools');
    key('keydown', { repeat: true }); assert.equal(dialog.open, true);
    key('keyup'); press(); assert.equal(dialog.open, false);
  });
  check(() => {
    key('keydown', { isTrusted: false }); document.focused = false; browser.dispatch('blur'); assert.equal(dialog.open, true);
    assert.equal(browser.__emberInputPaused, true); document.focused = true; browser.dispatch('focus');
    assert.equal(browser.__emberInputPaused, true); key('keydown');
    assert.equal(dialog.open, false, 'a fresh Escape acts after refocus without a delivered key-up');
    key('keyup'); press(); assert.equal(dialog.open, true); press();
  });
  check(() => {
    document.hidden = true; document.dispatch('visibilitychange');
    assert.equal(dialog.open, false); assert.equal(browser.__emberInputPaused, true);
    document.hidden = false; document.dispatch('visibilitychange');
    assert.equal(browser.__emberInputPaused, false);
  });
  check(() => {
    const down = browser.dispatch('pointerdown', { target: canvas });
    assert.equal(down.stopped, true); assert.equal(browser.__emberCaptureClickHeld, true);
    assert.equal(document.pointerLockElement, canvas); assert.equal(actions.at(-1), 'capture');
    assert.equal(browser.dispatch('mousedown', { target: canvas }).stopped, true);
    assert.equal(browser.dispatch('pointerup', { target: canvas }).stopped, true);
    assert.equal(browser.dispatch('mouseup', { target: canvas }).stopped, true);
    assert.equal(browser.dispatch('click', { target: canvas }).stopped, true);
    flushTimers(); assert.equal(browser.__emberCaptureClickHeld, false);
  });
  check(() => {
    document.exitPointerLock();
    browser.dispatch('pointerdown', { target: canvas });
    assert.equal(browser.__emberCaptureClickHeld, true);
    const next = browser.dispatch('pointerdown', { target: canvas });
    assert.equal(next.stopped, false, 'a lost capture button-up does not eat the next gameplay press');
    assert.equal(browser.__emberCaptureClickHeld, false);
    assert.equal(browser.dispatch('pointerup', { target: canvas }).stopped, false);
  });
  check(() => {
    nodes.get('btn-game-settings').dispatch('click');
    document.pointerLockElement = canvas; document.dispatch('pointerlockchange');
    assert.equal(document.pointerLockElement, null); assert.equal(dialog.open, true);
    nodes.get('settings-resume').dispatch('click');
  });
  check(() => {
    canvas.refuse = true; browser.dispatch('pointerdown', { target: canvas });
    browser.dispatch('pointerup', { target: canvas }); flushTimers();
  });
  await Promise.resolve();
  check(() => {
    assert.equal(dialog.open, false); assert.equal(browser.__emberInputPaused, false);
    assert.match(prompt.textContent, /capture was refused/);
    document.dispatch('pointerlockerror'); assert.match(prompt.textContent, /capture was refused/);
    media.matches = true; media.dispatch('change');
    assert.match(prompt.textContent, /capture was refused/); assert.match(prompt.textContent, /browser controls/);
    media.matches = false; media.dispatch('change');
  });
  check(() => {
    canvas.refuse = false; canvas.defer = true;
    browser.dispatch('pointerdown', { target: canvas }); browser.dispatch('pointerup', { target: canvas });
    assert.equal(document.pointerLockElement, null);
    flushTimers(1999); assert.doesNotMatch(prompt.textContent, /capture was refused/);
    flushTimers(2000); assert.match(prompt.textContent, /capture was refused/);
    canvas.complete();
    assert.equal(document.pointerLockElement, null, 'a grant after timeout is released');
  });
  check(() => {
    canvas.refuse = false;
    browser.dispatch('pointerdown', { target: canvas }); browser.dispatch('pointerup', { target: canvas }); flushTimers();
    media.matches = true; media.dispatch('change');
    document.deferRelease = true;
    actions.length = 0; press(); assert.deepEqual(actions, ['release']); assert.equal(dialog.open, false);
    assert.equal(document.pointerLockElement, canvas, 'the browser may report the old lock until the exit completes');
    assert.equal(browser.__emberPointerLockOwned, false, 'the engine gate closes before browser acknowledgement');
    document.finishRelease();
    press(); assert.equal(dialog.open, true, 'Escape reaches the menu when browser fullscreen cannot be exited');
    press(); assert.equal(dialog.open, false, 'Escape closes that menu');
    assert.match(prompt.textContent, /browser controls/);
    nodes.get('btn-game-settings').dispatch('click'); assert.equal(dialog.open, true);
    nodes.get('settings-resume').dispatch('click'); media.matches = false; media.dispatch('change');
  });
  check(() => {
    canvas.defer = true;
    browser.dispatch('pointerdown', { target: canvas }); browser.dispatch('pointerup', { target: canvas }); flushTimers();
    document.focused = false; browser.dispatch('blur'); document.focused = true; browser.dispatch('focus');
    document.deferRelease = true;
    canvas.complete();
    assert.equal(document.pointerLockElement, canvas, 'release acknowledgement can be delayed');
    assert.equal(browser.__emberPointerLockOwned, false, 'a cancelled late grant never opens the engine gate');
    document.finishRelease();
    assert.equal(document.pointerLockElement, null, 'a cancelled late grant is released');
    browser.dispatch('pointerdown', { target: canvas });
    assert.equal(document.pointerLockElement, canvas, 'the next click can capture');
    browser.dispatch('pointerup', { target: canvas }); flushTimers();
    document.exitPointerLock();
  });
  check(() => {
    browser.dispatch('keydown', { code: 'KeyW' });
    document.focused = false; browser.dispatch('blur'); document.focused = true; browser.dispatch('focus');
    assert.equal(browser.dispatch('keydown', { code: 'KeyW', repeat: true }).stopped, true,
      'a key held over refocus cannot resume movement');
    assert.equal(browser.dispatch('keydown', { code: 'KeyW' }).stopped, false,
      'the first fresh press plays even when key-up happened while unfocused');
    browser.dispatch('keyup', { code: 'KeyW' });
    browser.dispatch('keydown', { code: 'KeyW' });
    document.hidden = true; document.dispatch('visibilitychange');
    document.hidden = false; document.dispatch('visibilitychange');
    assert.equal(browser.dispatch('keydown', { code: 'KeyW', repeat: true }).stopped, true);
    assert.equal(browser.dispatch('keydown', { code: 'KeyW' }).stopped, false);
    browser.dispatch('keyup', { code: 'KeyW' });
  });
  check(() => {
    browser.dispatch('pointerdown', { target: canvas });
    document.focused = false; browser.dispatch('blur'); document.focused = true; browser.dispatch('focus');
    const first = browser.dispatch('pointerdown', { target: canvas });
    assert.equal(first.stopped, true, 'the first click after refocus captures without a lost button-up');
    assert.equal(document.pointerLockElement, canvas);
    browser.dispatch('pointerup', { target: canvas }); flushTimers();
    document.focused = false; browser.dispatch('blur'); document.focused = true; browser.dispatch('focus');
    browser.dispatch('pointerdown', { target: canvas }); browser.dispatch('pointerup', { target: canvas }); flushTimers();
    const fire = browser.dispatch('pointerdown', { target: canvas });
    assert.equal(fire.stopped, false, 'a fresh locked press acts after refocus');
    browser.dispatch('pointerup', { target: canvas });
    document.exitPointerLock();
  });
  check(() => {
    nodes.get('btn-game-settings').dispatch('click');
    const field = new FakeInput(); document.activeElement = field;
    assert.equal(browser.dispatch('keydown', { code: 'Escape', target: field }).stopped, false,
      'text input keeps its Escape');
    assert.equal(browser.dispatch('keyup', { code: 'Escape', target: field }).stopped, false);
    assert.equal(dialog.dispatch('cancel').prevented, true);
    assert.equal(dialog.open, true);
    assert.equal(browser.dispatch('keydown', { code: 'Escape', isComposing: true }).stopped, false,
      'composition is not interrupted');
    key('keyup');
    browser.dispatch('keydown', { code: 'KeyW' });
    nodes.get('settings-resume').dispatch('click');
    assert.equal(dialog.open, false);
    assert.equal(browser.dispatch('keydown', { code: 'KeyW', repeat: true }).stopped, true,
      'a held key cannot cross Resume');
    assert.equal(browser.dispatch('keydown', { code: 'KeyW' }).stopped, false);
    browser.dispatch('keyup', { code: 'KeyW' });
  });
  check(() => {
    browser.emberArenaSettingsUI.setPlaying(false); browser.emberArenaSettingsUI.open();
    assert.equal(dialog.open, true); press(); assert.equal(dialog.open, false);
  });

  // A fullscreen button is one activation: pointer lock is requested first,
  // then DOM fullscreen, while the match menu is already closed.
  check(() => {
    browser.emberArenaSettingsUI.setPlaying(true);
    actions.length = 0;
    nodes.get('settings-fullscreen').dispatch('click', { detail: 1 });
    assert.deepEqual(actions, ['capture', 'enter-fullscreen']);
    assert.equal(dialog.open, false); assert.equal(document.activeElement, canvas);
    assert.equal(canvas.focusOptions?.preventScroll, true);
    assert.equal(document.pointerLockElement, canvas);
    assert.equal(document.fullscreenElement, document.documentElement);
    assert.equal(browser.__emberCaptureClickHeld, false, 'the button click cannot be a game shot');
  });
  check(() => {
    clockMs += 499;
    const second = browser.dispatch('pointerdown', { target: canvas });
    assert.equal(second.stopped, true, 'a second primary press inside 500 ms cannot fire');
    assert.equal(browser.dispatch('mousedown', { target: canvas }).stopped, true);
    assert.equal(browser.dispatch('pointerup', { target: canvas }).stopped, true);
    assert.equal(browser.dispatch('mouseup', { target: canvas }).stopped, true);
    assert.equal(browser.dispatch('click', { target: canvas }).stopped, true);
    flushTimers(); clockMs += 1;
    const later = browser.dispatch('pointerdown', { target: canvas });
    assert.equal(later.stopped, false, 'a held press begun at the 500 ms boundary acts');
    assert.equal(browser.dispatch('pointerup', { target: canvas }).stopped, false);
  });
  await Promise.resolve(); flushTimers(1200);
  check(() => {
    actions.length = 0;
    nodes.get('btn-fullscreen').dispatch('click');
    assert.deepEqual(actions, ['exit-fullscreen'], 'button exit leaves the mouse rung for Escape');
    assert.equal(document.pointerLockElement, canvas); assert.equal(dialog.open, false);
    press(); assert.deepEqual(actions, ['exit-fullscreen', 'release']);
    press(); assert.equal(dialog.open, true);
  });
  await Promise.resolve();
  check(() => {
    browser.emberArenaSettingsUI.setPlaying(false); browser.emberArenaSettingsUI.setPlaying(true);
    document.deferFullscreen = true;
    actions.length = 0;
    nodes.get('settings-fullscreen').dispatch('click');
    assert.deepEqual(actions, ['capture', 'enter-fullscreen']);
    assert.equal(document.pointerLockElement, canvas); assert.equal(document.fullscreenElement, null);
    document.finishEnter();
    assert.equal(document.fullscreenElement, document.documentElement);
  });
  await Promise.resolve(); flushTimers(1200);
  check(() => {
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    canvas.defer = true;
    nodes.get('settings-fullscreen').dispatch('click');
    assert.equal(document.fullscreenElement, document.documentElement);
    assert.equal(document.pointerLockElement, null, 'fullscreen can acknowledge first');
    canvas.complete();
    assert.equal(document.pointerLockElement, canvas);
  });
  await Promise.resolve(); flushTimers(1200);
  check(() => {
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true); canvas.refuse = true;
    nodes.get('settings-fullscreen').dispatch('click');
    assert.equal(dialog.open, false); assert.equal(document.fullscreenElement, document.documentElement);
  });
  await Promise.resolve();
  check(() => {
    assert.match(prompt.textContent, /capture was refused/);
    canvas.refuse = false;
    browser.dispatch('pointerdown', { target: canvas });
    assert.equal(document.pointerLockElement, canvas, 'a new game click retries capture in fullscreen');
    browser.dispatch('pointerup', { target: canvas }); flushTimers();
  });
  check(() => {
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true); canvas.defer = true;
    nodes.get('settings-fullscreen').dispatch('click');
    assert.equal(document.fullscreenElement, document.documentElement);
    flushTimers(2000);
    assert.match(prompt.textContent, /capture was refused/);
    canvas.complete();
    assert.equal(document.pointerLockElement, null, 'an unanswered request is cancelled before retry');
    browser.dispatch('pointerdown', { target: canvas });
    assert.equal(document.pointerLockElement, canvas);
    browser.dispatch('pointerup', { target: canvas }); flushTimers();
  });
  check(() => {
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    document.refuseFullscreen = true;
    nodes.get('settings-fullscreen').dispatch('click');
  });
  await Promise.resolve(); await Promise.resolve();
  check(() => {
    assert.equal(document.fullscreenElement, null);
    assert.equal(document.pointerLockElement, null, 'fullscreen refusal releases the first lock');
    assert.equal(dialog.open, true, 'fullscreen refusal returns the menu');
    assert.match(nodes.get('settings-feedback').textContent, /Fullscreen was refused/);
    assert.equal(nodes.get('settings-fullscreen').disabled, false, 'fullscreen refusal permits a retry');
    document.refuseFullscreen = false;
  });
  check(() => {
    document.deferFullscreen = true; canvas.defer = true;
    nodes.get('settings-fullscreen').dispatch('click');
    const before = actions.length;
    nodes.get('settings-fullscreen').dispatch('click');
    assert.equal(actions.length, before, 'a second button press while pending does nothing');
    browser.dispatch('resize');
    browser.dispatch('blur');
    document.hidden = true; document.dispatch('visibilitychange');
    document.hidden = false; document.dispatch('visibilitychange');
    canvas.complete(); document.finishEnter();
    assert.equal(document.pointerLockElement, canvas);
    assert.equal(dialog.open, false);
  });
  await Promise.resolve(); flushTimers(1200);
  check(() => {
    assert.equal(browser.__emberPointerLockOwned, true, 'transient fullscreen events keep the requested lock');
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    canvas.defer = true; document.deferFullscreen = true;
    nodes.get('settings-fullscreen').dispatch('click');
    press();
    assert.equal(dialog.open, true, 'Escape cancels a pending entry');
    assert.equal(browser.__emberPointerLockOwned, false);
    canvas.complete(); document.finishEnter();
  });
  await Promise.resolve(); await Promise.resolve();
  check(() => {
    assert.equal(document.pointerLockElement, null);
    assert.equal(document.fullscreenElement, null, 'a late fullscreen grant after Escape is exited');
    browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    canvas.defer = true; document.deferFullscreen = true;
    nodes.get('settings-fullscreen').dispatch('click');
    browser.emberArenaSettingsUI.setPlaying(false);
    canvas.complete(); document.finishEnter();
    assert.equal(document.pointerLockElement, null);
    assert.equal(document.fullscreenElement, null, 'match end cancels pending entry');
  });
  await Promise.resolve(); flushTimers(1200);
  check(() => {
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    canvas.defer = true; document.deferFullscreen = true;
    nodes.get('settings-fullscreen').dispatch('click');
    document.focused = false; browser.dispatch('blur');
    flushTimers(1200);
    canvas.complete(); document.finishEnter();
    assert.equal(browser.__emberPointerLockOwned, false, 'real focus loss cancels pending capture');
    assert.equal(document.pointerLockElement, null);
    document.focused = true; browser.dispatch('focus');
  });
  await Promise.resolve();
  check(() => {
    browser.emberArenaSettingsUI.setPlaying(true);
    nodes.get('settings-fullscreen').dispatch('click', { detail: 0 });
    assert.equal(document.pointerLockElement, canvas, 'keyboard button activation requests capture');
    assert.equal(document.fullscreenElement, document.documentElement);
    assert.equal(canvas.focusOptions?.preventScroll, true);
  });
  await Promise.resolve(); flushTimers(1200);
  check(() => {
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    assert.equal(browser.dispatch('pointerdown', {
      target: nodes.get('settings-fullscreen'), pointerType: 'touch',
    }).stopped, true, 'the dialog stops the touch before the button listener');
    nodes.get('settings-fullscreen').dispatch('click', { detail: 1 });
    assert.equal(dialog.open, false);
    assert.equal(document.fullscreenElement, document.documentElement);
    assert.equal(document.pointerLockElement, null, 'touch enters fullscreen without mouse capture');
    assert.doesNotMatch(prompt.textContent, /capture was refused/);
  });
  await Promise.resolve(); flushTimers(1200);
  check(() => {
    // The page button is handled at the window capture phase; a second pending
    // entry cannot borrow the first entry's 1200 ms focus grace.
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    nodes.get('settings-fullscreen').dispatch('click');
    elapse(800);
    nodes.get('btn-fullscreen').dispatch('click');
    nodes.get('btn-fullscreen').dispatch('click');
    elapse(400);
    document.focused = false; browser.dispatch('blur');
    assert.equal(browser.__emberInputPaused, false, 'the second entry owns its grace');
    elapse(800);
    assert.equal(browser.__emberInputPaused, true, 'the second grace rechecks real focus loss');
    assert.equal(document.pointerLockElement, null);
    document.focused = true; browser.dispatch('focus');
  });
  check(() => {
    elapse(1200);
    document.focused = true; browser.dispatch('blur');
    assert.equal(browser.__emberInputPaused, true, 'an ordinary blur loses focus even if hasFocus is stale');
    assert.match(prompt.textContent, /refocus/);
    browser.dispatch('focus');
    assert.equal(browser.__emberInputPaused, false);
  });
  check(() => {
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    document.deferFullscreen = true;
    nodes.get('settings-fullscreen').dispatch('click');
    flushTimers(1200);
    assert.equal(dialog.open, false, 'an unanswered request keeps the requested play state');
    assert.equal(document.pointerLockElement, canvas);
    assert.match(nodes.get('settings-fullscreen-help').textContent, /not responded/);
    assert.doesNotMatch(nodes.get('settings-fullscreen-help').textContent, /refused/);
    document.finishEnter();
    assert.equal(document.fullscreenElement, document.documentElement, 'a late grant completes entry');
    assert.equal(document.pointerLockElement, canvas);
  });
  await Promise.resolve();
  check(() => {
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    document.deferFullscreen = true; canvas.defer = true;
    nodes.get('settings-fullscreen').dispatch('click');
    nodes.get('btn-game-settings').dispatch('click');
    assert.equal(dialog.open, true, 'Settings cancels the whole entry');
    canvas.complete(); document.finishEnter();
    assert.equal(document.pointerLockElement, null);
    assert.equal(document.fullscreenElement, null);
    actions.length = 0; press();
    assert.equal(dialog.open, false, 'one Escape closes only the menu');
    assert.deepEqual(actions, [], 'closing Settings takes no platform rung');
  });
  await Promise.resolve();
  check(() => {
    // A stage-button cancellation returns to base; a panel-button cancellation
    // returns to the panel. Neither delayed browser grant survives Escape.
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    nodes.get('settings-resume').dispatch('click');
    document.deferFullscreen = true; canvas.defer = true;
    nodes.get('btn-fullscreen').dispatch('click'); press();
    assert.equal(dialog.open, false, 'stage entry cancels to base');
    canvas.complete(); document.finishEnter();
    assert.equal(document.fullscreenElement, null);
    assert.equal(document.pointerLockElement, null);
    browser.emberArenaSettingsUI.open();
    document.deferFullscreen = true; canvas.defer = true;
    nodes.get('settings-fullscreen').dispatch('click'); press();
    assert.equal(dialog.open, true, 'panel entry cancels to panel');
    canvas.complete(); document.finishEnter();
  });
  await Promise.resolve();
  check(() => {
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    document.dropLockOnEnter = true;
    nodes.get('settings-fullscreen').dispatch('click');
    assert.equal(document.fullscreenElement, document.documentElement);
    assert.equal(document.pointerLockElement, null);
    assert.match(prompt.textContent, /click game to capture/);
    assert.match(prompt.textContent, /leave fullscreen/);
    assert.doesNotMatch(prompt.textContent, /Esc for menu/);
    document.dropLockOnEnter = false;
  });
  await Promise.resolve(); flushTimers(1200);
  check(() => {
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    canvas.defer = true;
    nodes.get('settings-fullscreen').dispatch('click');
    flushTimers();
    assert.equal(document.pointerLockElement, null, 'lock acknowledgement is still pending');
    assert.equal(browser.dispatch('pointerdown', { target: canvas }).stopped, true,
      'the rapid second press is consumed before lock acknowledgement too');
    assert.equal(browser.dispatch('pointerup', { target: canvas }).stopped, true);
    canvas.complete();
    assert.equal(document.pointerLockElement, canvas);
  });
  await Promise.resolve(); flushTimers(1200);
  check(() => {
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.setPlaying(true);
    canvas.requestPointerLock = undefined;
    nodes.get('settings-fullscreen').dispatch('click');
    assert.equal(document.fullscreenElement, document.documentElement);
    assert.equal(dialog.open, false);
    assert.equal(document.pointerLockElement, null);
    assert.doesNotMatch(prompt.textContent, /capture was refused/);
  });
  await Promise.resolve(); flushTimers(1200);
  check(() => {
    document.exitFullscreen(); browser.emberArenaSettingsUI.setPlaying(false);
    browser.emberArenaSettingsUI.open();
    nodes.get('settings-fullscreen').dispatch('click');
    assert.equal(dialog.open, true, 'before a match fullscreen keeps the setup panel');
    assert.equal(document.fullscreenElement, document.documentElement);
    assert.equal(document.pointerLockElement, null);
  });
}
run().catch(error => { console.error(error); process.exitCode = 1; });
