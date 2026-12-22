/* Cortex playground.
   One page, no build step, no dependencies: the compiler and VM ship as
   cortex.wasm, and everything else here is the editor around them. */

const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];
const clamp = (value, min, max) => Math.min(max, Math.max(min, value));
const enc = new TextEncoder();
const dec = new TextDecoder();

const debounce = (fn, wait) => {
  let timer = 0;
  return (...args) => {
    clearTimeout(timer);
    timer = setTimeout(() => fn(...args), wait);
  };
};

const escapeHtml = (text) =>
  text.replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]);

const storage = {
  get(key, fallback) {
    try {
      const raw = localStorage.getItem(`cortex.playground.${key}`);
      return raw === null ? fallback : JSON.parse(raw);
    } catch {
      return fallback;
    }
  },
  set(key, value) {
    try {
      localStorage.setItem(`cortex.playground.${key}`, JSON.stringify(value));
    } catch {
      /* private mode or a full quota: the playground still works, it just forgets. */
    }
  },
};

/* ---------------- lexer ---------------- */

const KEYWORDS = new Set([
  'show', 'if', 'elif', 'else', 'then', 'repeat', 'times', 'while', 'for', 'each',
  'from', 'to', 'in', 'func', 'function', 'method', 'return', 'break', 'continue',
  'true', 'false', 'null', 'and', 'or', 'not', 'use', 'input', 'class', 'inherit',
  'async', 'await', 'try', 'catch', 'throw', 'match', 'test', 'property', 'lambda',
  'pass', 'is', 'set', 'raise', 'me', 'super', 'yield', 'global', 'as',
]);

/* Words that read as English in the natural-syntax form ("set x to 3",
   "if a is greater than b"). They are highlighted, not reserved. */
const SOFT_WORDS = new Set([
  'greater', 'less', 'than', 'equal', 'at', 'most', 'least', 'does', 'contains',
  'starts', 'ends', 'with', 'between', 'of', 'by', 'step', 'every',
]);

const BUILTINS = new Set([
  'len', 'str', 'num', 'int', 'float', 'bool', 'list', 'dict', 'set', 'range',
  'type', 'sum', 'sum_list', 'abs', 'min', 'max', 'round', 'sort', 'sorted',
  'keys', 'values', 'push', 'pop', 'find', 'replace', 'matches', 'lower', 'upper',
  'split', 'join', 'trim', 'chr', 'ord', 'time', 'clock', 'sleep', 'random',
  'uuid', 'sha256', 'json_parse', 'json_stringify', 'json_encode', 'json_decode',
  'read_file', 'write_file', 'exit', 'panic', 'assert',
  'canvas_new', 'canvas_clear', 'canvas_line', 'canvas_rect', 'canvas_fill_rect',
  'canvas_round_rect', 'canvas_circle', 'canvas_fill_circle', 'canvas_text',
  'canvas_pixel', 'canvas_width', 'canvas_height', 'canvas_save',
  'web_fetch', 'web_request', 'web_render', 'web_title', 'web_css', 'web_route',
  'web_storage_get', 'web_storage_set', 'http_get', 'http_post', 'http_request',
  'tcp_connect', 'tcp_send', 'tcp_recv', 'tcp_close', 'serialize', 'deserialize',
]);

const OPERATORS = [
  '**=', '//=', '==', '!=', '<=', '>=', '**', '//', '->', '+=', '-=', '*=', '/=', '%=',
  '&', '|', '^', '~', '<', '>', '=', '+', '-', '*', '/', '%', '!',
];

const PUNCT = new Set(['(', ')', '[', ']', '{', '}', ',', ':', '.', ';']);

const IDENT_START = /[A-Za-z_\u00C0-\uFFFF]/;
const IDENT_PART = /[A-Za-z0-9_\u00C0-\uFFFF]/;

function lex(source) {
  const tokens = [];
  let index = 0;
  let line = 1;
  let column = 1;

  const push = (type, start, startLine, startColumn) => {
    tokens.push({
      type,
      value: source.slice(start, index),
      line: startLine,
      column: startColumn,
    });
  };

  while (index < source.length) {
    const char = source[index];
    const start = index;
    const startLine = line;
    const startColumn = column;

    if (char === '\n') {
      index += 1;
      line += 1;
      column = 1;
      continue;
    }

    if (char === ' ' || char === '\t' || char === '\r') {
      while (index < source.length && /[ \t\r]/.test(source[index])) {
        index += 1;
        column += 1;
      }
      continue;
    }

    if (char === '#') {
      while (index < source.length && source[index] !== '\n') {
        index += 1;
        column += 1;
      }
      push('comment', start, startLine, startColumn);
      continue;
    }

    // f-strings: f"...{expr}..." keeps the prefix out of the string body.
    const isFString = (char === 'f' || char === 'F') && /["']/.test(source[index + 1] || '');
    if (char === '"' || char === "'" || isFString) {
      if (isFString) {
        index += 1;
        column += 1;
      }
      const quote = source[index];
      index += 1;
      column += 1;
      while (index < source.length) {
        const c = source[index];
        if (c === '\\') {
          index += 2;
          column += 2;
          continue;
        }
        index += 1;
        if (c === '\n') {
          line += 1;
          column = 1;
          continue;
        }
        column += 1;
        if (c === quote) break;
      }
      push(isFString ? 'fstring' : 'string', start, startLine, startColumn);
      continue;
    }

    if (/[0-9]/.test(char) || (char === '.' && /[0-9]/.test(source[index + 1] || ''))) {
      while (index < source.length && /[0-9_]/.test(source[index])) {
        index += 1;
        column += 1;
      }
      if (source[index] === '.' && /[0-9]/.test(source[index + 1] || '')) {
        index += 1;
        column += 1;
        while (index < source.length && /[0-9_]/.test(source[index])) {
          index += 1;
          column += 1;
        }
      }
      if (/[eE]/.test(source[index] || '') && /[-+0-9]/.test(source[index + 1] || '')) {
        index += 2;
        column += 2;
        while (index < source.length && /[0-9]/.test(source[index])) {
          index += 1;
          column += 1;
        }
      }
      push('number', start, startLine, startColumn);
      continue;
    }

    if (IDENT_START.test(char)) {
      while (index < source.length && IDENT_PART.test(source[index])) {
        index += 1;
        column += 1;
      }
      const word = source.slice(start, index);
      let type = 'ident';
      if (KEYWORDS.has(word)) type = 'keyword';
      else if (SOFT_WORDS.has(word)) type = 'keyword';
      else if (BUILTINS.has(word)) type = 'builtin';
      else if (source[index] === '(') type = 'function';
      else if (word === 'true' || word === 'false' || word === 'null') type = 'bool';
      tokens.push({ type, value: word, line: startLine, column: startColumn });
      continue;
    }

    const operator = OPERATORS.find((op) => source.startsWith(op, index));
    if (operator) {
      index += operator.length;
      column += operator.length;
      push('operator', start, startLine, startColumn);
      continue;
    }

    if (PUNCT.has(char)) {
      index += 1;
      column += 1;
      push('punct', start, startLine, startColumn);
      continue;
    }

    index += 1;
    column += 1;
    push('ident', start, startLine, startColumn);
  }

  return tokens;
}

function highlight(source) {
  const tokens = lex(source);
  let html = '';
  let cursor = 0;
  for (const token of tokens) {
    const start = source.indexOf(token.value, cursor);
    if (start < 0) continue;
    if (start > cursor) html += escapeHtml(source.slice(cursor, start));
    const cls = token.type === 'ident' ? 'tok-ident' : `tok-${token.type}`;
    html += `<span class="${cls}">${escapeHtml(token.value)}</span>`;
    cursor = start + token.value.length;
  }
  html += escapeHtml(source.slice(cursor));
  return html;
}

/* Declarations for the outline panel: real tokens, no parsing guesses. */
function outlineOf(source) {
  const tokens = lex(source);
  const items = [];
  for (let i = 0; i < tokens.length; i += 1) {
    const token = tokens[i];
    const next = tokens[i + 1];
    if (token.type !== 'keyword' || !next) continue;
    if (token.value === 'func' || token.value === 'function' || token.value === 'method') {
      items.push({ kind: 'func', name: next.value, line: next.line });
    } else if (token.value === 'class') {
      items.push({ kind: 'class', name: next.value, line: next.line });
    } else if (token.value === 'property') {
      items.push({ kind: 'prop', name: next.value, line: next.line });
    }
  }
  return items;
}

/* ---------------- elements ---------------- */

const ui = {
  shell: $('#shell'),
  explorer: $('#explorer'),
  examples: $('#examples'),
  filter: $('#example-filter'),
  tabs: $('#tabs'),
  source: $('#source'),
  highlight: $('#highlight'),
  gutter: $('#gutter'),
  activeline: $('#activeline'),
  output: $('#output'),
  outputEmpty: $('#output-empty'),
  status: $('#status'),
  cursor: $('#cursor'),
  selection: $('#selection'),
  problems: $('#problems'),
  problemsEmpty: $('#problems-empty'),
  badgeProblems: $('#badge-problems'),
  badgeOutput: $('#badge-output'),
  tokens: $('#tokens tbody'),
  outline: $('#outline'),
  stats: $('#stats'),
  screen: $('#screen'),
  canvasEmpty: $('#canvas-empty'),
  app: $('#app'),
  appWrap: $('#app-wrap'),
  timing: $('#timing-chip'),
  memory: $('#mem-chip'),
  palette: $('#palette'),
  paletteInput: $('#palette-input'),
  paletteList: $('#palette-list'),
  shortcutsModal: $('#shortcuts-modal'),
  keys: $('#keys'),
  toasts: $('#toasts'),
  findbar: $('#findbar'),
  findInput: $('#find-input'),
  findCount: $('#find-count'),
};

/* ---------------- state ---------------- */

const DEFAULT_TAB = { name: 'main.cortex', code: 'show "Hello, Cortex!"\nshow "مرحبا بالعالم"\n' };

const state = {
  tabs: [],
  active: 0,
  theme: storage.get('theme', null),
  fontSize: storage.get('fontSize', 14),
  split: storage.get('split', 54),
  explorer: storage.get('explorer', true),
  panel: storage.get('panel', 'output'),
  dirty: false,
};

const activeTab = () => state.tabs[state.active];

const persist = debounce(() => {
  storage.set('workspace', {
    tabs: state.tabs.map(({ name, code }) => ({ name, code })),
    active: state.active,
  });
  storage.set('theme', state.theme);
  storage.set('fontSize', state.fontSize);
  storage.set('split', state.split);
  storage.set('explorer', state.explorer);
  storage.set('panel', state.panel);
}, 400);

/* ---------------- editor ---------------- */

function lineCount(text) {
  let count = 1;
  for (let i = 0; i < text.length; i += 1) if (text[i] === '\n') count += 1;
  return count;
}

function renderGutter() {
  const total = lineCount(ui.source.value);
  const activeLine = ui.source.value.slice(0, ui.source.selectionStart).split('\n').length;
  let html = '';
  for (let i = 1; i <= total; i += 1) {
    html += `<div class="gutter__line${i === activeLine ? ' is-active' : ''}">${i}</div>`;
  }
  ui.gutter.innerHTML = html;
  const lineHeight = parseFloat(getComputedStyle(ui.source).lineHeight) || 20;
  ui.activeline.style.top = `${14 + (activeLine - 1) * lineHeight - ui.source.scrollTop}px`;
  ui.activeline.style.height = `${lineHeight}px`;
}

function renderHighlight() {
  // A trailing newline needs a placeholder row or the last line collapses.
  ui.highlight.innerHTML = `${highlight(ui.source.value)}\n`;
}

function syncScroll() {
  ui.highlight.scrollTop = ui.source.scrollTop;
  ui.highlight.scrollLeft = ui.source.scrollLeft;
  ui.gutter.scrollTop = ui.source.scrollTop;
  renderGutter();
}

function updateCursor() {
  const before = ui.source.value.slice(0, ui.source.selectionStart);
  const lines = before.split('\n');
  ui.cursor.textContent = `Ln ${lines.length}, Col ${lines[lines.length - 1].length + 1}`;
  const selected = ui.source.selectionEnd - ui.source.selectionStart;
  ui.selection.hidden = selected === 0;
  if (selected) ui.selection.textContent = `${selected} selected`;
}

function refreshEditor() {
  renderHighlight();
  renderGutter();
  updateCursor();
  scheduleDerived();
}

function setCode(code, { keepCursor = false } = {}) {
  const tab = activeTab();
  if (!tab) return;
  const position = keepCursor ? ui.source.selectionStart : 0;
  tab.code = code;
  ui.source.value = code;
  ui.source.setSelectionRange(Math.min(position, code.length), Math.min(position, code.length));
  refreshEditor();
  syncScroll();
  persist();
}

function setStatus(text, kind = '') {
  ui.status.textContent = text;
  ui.status.className = `status ${kind}`.trim();
}

/* Line-level edits used by the key handler. */
function lineBounds(text, position) {
  const start = text.lastIndexOf('\n', position - 1) + 1;
  let end = text.indexOf('\n', position);
  if (end < 0) end = text.length;
  return [start, end];
}

function indentUnit() {
  return '  ';
}

function toggleComment() {
  const { selectionStart: start, selectionEnd: end, value } = ui.source;
  const [blockStart] = lineBounds(value, start);
  const [, blockEnd] = lineBounds(value, end);
  const block = value.slice(blockStart, blockEnd);
  const lines = block.split('\n');
  const commented = lines.every((line) => line.trim() === '' || line.trimStart().startsWith('#'));
  const next = lines
    .map((line) => {
      if (line.trim() === '') return line;
      if (commented) return line.replace(/^(\s*)# ?/, '$1');
      return line.replace(/^(\s*)/, '$1# ');
    })
    .join('\n');
  ui.source.setRangeText(next, blockStart, blockEnd, 'select');
  refreshEditor();
  persist();
}

function indentSelection(outdent) {
  const { selectionStart: start, selectionEnd: end, value } = ui.source;
  const [blockStart] = lineBounds(value, start);
  const [, blockEnd] = lineBounds(value, end);
  const block = value.slice(blockStart, blockEnd);
  const unit = indentUnit();
  const next = block
    .split('\n')
    .map((line) => {
      if (outdent) return line.startsWith(unit) ? line.slice(unit.length) : line.replace(/^\s/, '');
      return line.trim() === '' ? line : unit + line;
    })
    .join('\n');
  ui.source.setRangeText(next, blockStart, blockEnd, 'select');
  refreshEditor();
  persist();
}

function duplicateLine() {
  const { selectionStart: start, value } = ui.source;
  const [blockStart, blockEnd] = lineBounds(value, start);
  const line = value.slice(blockStart, blockEnd);
  ui.source.setRangeText(`${line}\n${line}`, blockStart, blockEnd, 'end');
  refreshEditor();
  persist();
}

function moveLine(direction) {
  const { selectionStart: start, value } = ui.source;
  const [blockStart, blockEnd] = lineBounds(value, start);
  if (direction < 0 && blockStart === 0) return;
  if (direction > 0 && blockEnd >= value.length) return;
  const line = value.slice(blockStart, blockEnd);
  if (direction < 0) {
    const previousEnd = blockStart - 1;
    const previousStart = value.lastIndexOf('\n', previousEnd - 1) + 1;
    const previous = value.slice(previousStart, previousEnd);
    ui.source.setRangeText(`${line}\n${previous}`, previousStart, blockEnd, 'end');
    ui.source.setSelectionRange(previousStart + line.length + 1, previousStart + line.length + 1);
  } else {
    const nextEnd = value.indexOf('\n', blockEnd + 1);
    const stop = nextEnd < 0 ? value.length : nextEnd;
    const next = value.slice(blockEnd + 1, stop);
    ui.source.setRangeText(`${next}\n${line}`, blockStart, stop, 'end');
    const caret = blockStart + next.length + 1 + line.length;
    ui.source.setSelectionRange(caret, caret);
  }
  refreshEditor();
  persist();
}

const PAIRS = { '(': ')', '[': ']', '{': '}', '"': '"', "'": "'" };

function handleEditorKey(event) {
  const mod = event.ctrlKey || event.metaKey;
  const { selectionStart: start, selectionEnd: end, value } = ui.source;

  if (mod && event.key === 'Enter') {
    event.preventDefault();
    run();
    return;
  }
  if (mod && event.key === '/') {
    event.preventDefault();
    toggleComment();
    return;
  }
  if (mod && (event.key === 'd' || event.key === 'D')) {
    event.preventDefault();
    duplicateLine();
    return;
  }
  if (mod && (event.key === 'f' || event.key === 'F')) {
    event.preventDefault();
    openFind();
    return;
  }
  if (mod && (event.key === 'g' || event.key === 'G')) {
    event.preventDefault();
    gotoLinePrompt();
    return;
  }
  if (event.altKey && (event.key === 'ArrowUp' || event.key === 'ArrowDown')) {
    event.preventDefault();
    moveLine(event.key === 'ArrowUp' ? -1 : 1);
    return;
  }

  if (event.key === 'Tab') {
    event.preventDefault();
    if (start !== end || event.shiftKey) indentSelection(event.shiftKey);
    else ui.source.setRangeText(indentUnit(), start, end, 'end');
    refreshEditor();
    persist();
    return;
  }

  if (event.key === 'Enter') {
    const [blockStart] = lineBounds(value, start);
    const line = value.slice(blockStart, start);
    const indent = line.match(/^\s*/)[0];
    const opensBlock = /[{(:]\s*$/.test(line);
    const extra = opensBlock ? indentUnit() : '';
    event.preventDefault();
    ui.source.setRangeText(`\n${indent}${extra}`, start, end, 'end');
    refreshEditor();
    persist();
    return;
  }

  if (PAIRS[event.key]) {
    event.preventDefault();
    const close = PAIRS[event.key];
    if (start !== end) {
      const selected = value.slice(start, end);
      ui.source.setRangeText(`${event.key}${selected}${close}`, start, end, 'select');
      ui.source.setSelectionRange(start + 1, start + 1 + selected.length);
    } else {
      ui.source.setRangeText(`${event.key}${close}`, start, end, 'end');
      ui.source.setSelectionRange(start + 1, start + 1);
    }
    refreshEditor();
    persist();
    return;
  }

  if (event.key === 'Backspace' && start === end && start > 0) {
    const before = value[start - 1];
    const after = value[start];
    if (PAIRS[before] === after) {
      event.preventDefault();
      ui.source.setRangeText('', start - 1, start + 1, 'end');
      refreshEditor();
      persist();
    }
  }
}

/* ---------------- tabs ---------------- */

let tabSeq = 0;

function renderTabs() {
  ui.tabs.innerHTML = '';
  state.tabs.forEach((tab, index) => {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = `tab${index === state.active ? ' is-active' : ''}${tab.dirty ? ' is-dirty' : ''}`;
    button.setAttribute('role', 'tab');
    button.setAttribute('aria-selected', String(index === state.active));
    button.innerHTML = `<span class="tab__dot" aria-hidden="true"></span><span>${escapeHtml(tab.name)}</span>`;
    const close = document.createElement('span');
    close.className = 'tab__close';
    close.setAttribute('role', 'button');
    close.setAttribute('aria-label', `Close ${tab.name}`);
    close.innerHTML = '<svg class="ico"><use href="#i-close"/></svg>';
    close.addEventListener('click', (event) => {
      event.stopPropagation();
      closeTab(index);
    });
    button.append(close);
    button.addEventListener('click', () => selectTab(index));
    ui.tabs.append(button);
  });

  const add = document.createElement('button');
  add.type = 'button';
  add.className = 'icon-btn icon-btn--sm tab-add';
  add.setAttribute('aria-label', 'New file');
  add.innerHTML = '<svg class="ico"><use href="#i-plus"/></svg>';
  add.addEventListener('click', () => newFile());
  ui.tabs.append(add);
}

function selectTab(index) {
  if (index === state.active) return;
  state.active = clamp(index, 0, state.tabs.length - 1);
  const tab = activeTab();
  ui.source.value = tab.code;
  renderTabs();
  refreshEditor();
  syncScroll();
  persist();
}

function closeTab(index) {
  if (state.tabs.length === 1) {
    state.tabs[0] = { id: ++tabSeq, name: 'main.cortex', code: '', dirty: false };
    state.active = 0;
  } else {
    state.tabs.splice(index, 1);
    state.active = clamp(state.active > index ? state.active - 1 : state.active, 0, state.tabs.length - 1);
  }
  ui.source.value = activeTab().code;
  renderTabs();
  refreshEditor();
  persist();
}

function openBuffer(name, code, { activate = true } = {}) {
  const existing = state.tabs.findIndex((tab) => tab.name === name);
  if (existing >= 0) {
    state.tabs[existing].code = code;
    state.tabs[existing].dirty = false;
    if (activate) selectTab(existing);
  } else {
    state.tabs.push({ id: ++tabSeq, name, code, dirty: false });
    if (activate) state.active = state.tabs.length - 1;
  }
  if (activate) {
    ui.source.value = activeTab().code;
    renderTabs();
    refreshEditor();
    syncScroll();
  }
  persist();
}

function newFile() {
  const name = `untitled-${state.tabs.length + 1}.cortex`;
  openBuffer(name, '');
  ui.source.focus();
}

/* ---------------- examples ---------------- */

const EXAMPLES = [
  { id: 'hello', title: 'Hello, world', file: 'hello.cortex', group: 'Start here', blurb: 'Two lines of output, English and Arabic.' },
  { id: 'basics', title: 'Values and strings', file: 'basics.cortex', group: 'Start here', blurb: 'Numbers, text, arithmetic and formatting.' },
  { id: 'fizzbuzz', title: 'FizzBuzz', file: 'fizzbuzz.cortex', group: 'Start here', blurb: 'Loops and conditions, the classic.' },
  { id: 'natural', title: 'Natural syntax', file: 'natural.cortex', group: 'Start here', blurb: 'The same language written as English.' },
  { id: 'collections', title: 'Lists and dicts', file: 'collections.cortex', group: 'Data', blurb: 'Indexing, iteration and aggregation.' },
  { id: 'functions', title: 'Functions and recursion', file: 'functions.cortex', group: 'Data', blurb: 'Definitions, parameters, recursion.' },
  { id: 'errors', title: 'Try / catch', file: 'errors.cortex', group: 'Data', blurb: 'Throwing, catching and reading the message.' },
  { id: 'classes', title: 'Classes and inheritance', file: 'classes.cortex', group: 'Objects', blurb: 'Methods, constructors and overriding.' },
  { id: 'match', title: 'Pattern matching', file: 'match.cortex', group: 'Objects', blurb: 'Arms over values, with an else branch.' },
  { id: 'arabic', title: 'Arabic text', file: 'arabic.cortex', group: 'Text', blurb: 'RTL strings, concatenation, lengths.' },
  { id: 'fetch', title: 'Fetch a URL', file: 'fetch.cortex', group: 'Web', blurb: 'Async callbacks over the page fetch API.' },
  { id: 'chart', title: 'Draw a chart', file: 'chart.cortex', group: 'Graphics', blurb: 'Canvas pixels computed by the VM.' },
  { id: 'pixels', title: 'Plot a function', file: 'pixels.cortex', group: 'Graphics', blurb: 'A sine curve drawn pixel by pixel.' },
];

let examplesById = new Map(EXAMPLES.map((example) => [example.id, example]));

function renderExamples(filter = '') {
  const needle = filter.trim().toLowerCase();
  const groups = new Map();
  for (const example of EXAMPLES) {
    const haystack = `${example.title} ${example.blurb} ${example.group}`.toLowerCase();
    if (needle && !haystack.includes(needle)) continue;
    if (!groups.has(example.group)) groups.set(example.group, []);
    groups.get(example.group).push(example);
  }
  ui.examples.innerHTML = '';
  if (!groups.size) {
    ui.examples.innerHTML = '<p class="examples__empty">Nothing matches that filter.</p>';
    return;
  }
  for (const [group, items] of groups) {
    const heading = document.createElement('p');
    heading.className = 'examples__group';
    heading.textContent = group;
    ui.examples.append(heading);
    for (const example of items) {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'example';
      button.dataset.example = example.id;
      button.innerHTML =
        `<span class="example__name">${escapeHtml(example.title)}</span>` +
        `<span class="example__tag">${example.file.split('.')[0]}</span>` +
        `<span class="example__blurb">${escapeHtml(example.blurb)}</span>`;
      button.addEventListener('click', () => openExample(example.id));
      ui.examples.append(button);
    }
  }
  markActiveExample();
}

function markActiveExample() {
  const tab = activeTab();
  const name = tab ? tab.name : '';
  $$('.example', ui.examples).forEach((button) => {
    const example = examplesById.get(button.dataset.example);
    button.classList.toggle('is-active', Boolean(example && example.file === name));
  });
}

async function openExample(id, { run: shouldRun = true } = {}) {
  closeMobileExplorer();
  const example = examplesById.get(id) || examplesById.get('hello');
  try {
    const response = await fetch(`examples/${example.file}`);
    if (!response.ok) throw new Error(`cannot load ${example.file} (${response.status})`);
    openBuffer(example.file, await response.text());
    markActiveExample();
    if (shouldRun) run();
    const url = new URL(location.href);
    url.searchParams.set('example', example.id);
    url.hash = '';
    history.replaceState(null, '', url);
  } catch (error) {
    toast(`Could not load the example: ${error.message}`);
  }
}

/* ---------------- runtime ---------------- */

let wasm = null;
let memory = null;
let runtimeBytes = 0;

const canvasCtx = ui.screen.getContext('2d');

function readString(pointer, length) {
  return dec.decode(new Uint8Array(memory.buffer, pointer, length));
}

function alloc(text) {
  const bytes = enc.encode(text);
  const pointer = wasm.cortex_alloc(bytes.length);
  new Uint8Array(memory.buffer, pointer, bytes.length).set(bytes);
  return [pointer, bytes.length];
}

function outputText() {
  return readString(wasm.cortex_output_ptr(), wasm.cortex_output_len());
}

function drawCanvas() {
  if (!wasm) return;
  const width = wasm.cortex_canvas_width();
  const height = wasm.cortex_canvas_height();
  if (!width || !height) {
    ui.screen.hidden = true;
    ui.canvasEmpty.hidden = false;
    return;
  }
  const pixels = new Uint8ClampedArray(
    memory.buffer,
    wasm.cortex_canvas_ptr(),
    wasm.cortex_canvas_len(),
  ).slice();
  ui.screen.width = width;
  ui.screen.height = height;
  ui.screen.hidden = false;
  ui.canvasEmpty.hidden = true;
  canvasCtx.putImageData(new ImageData(pixels, width, height), 0, 0);
}

function dispatch(name, payload) {
  if (!wasm) return;
  const [handlerPointer, handlerLength] = alloc(name);
  const [payloadPointer, payloadLength] = alloc(payload || '');
  const code = wasm.cortex_dispatch(handlerPointer, handlerLength, payloadPointer, payloadLength);
  wasm.cortex_dealloc(handlerPointer, handlerLength);
  wasm.cortex_dealloc(payloadPointer, payloadLength);
  const text = outputText();
  if (text) showOutput(text, Boolean(code));
  if (code) setStatus('Handler error', 'error');
  drawCanvas();
}

function bindHandlers(root) {
  $$('[data-cortex-on]', root).forEach((element) => {
    const spec = element.getAttribute('data-cortex-on') || '';
    const split = spec.indexOf(':');
    if (split < 0) return;
    const type = spec.slice(0, split).trim();
    const handler = spec.slice(split + 1).trim();
    element.addEventListener(type, (event) => {
      if (type === 'submit') {
        event.preventDefault();
        const data = {};
        new FormData(element).forEach((value, key) => { data[key] = value; });
        dispatch(handler, JSON.stringify(data));
      } else if (type === 'input' || type === 'change') {
        dispatch(handler, JSON.stringify({ name: element.name, value: element.value }));
      } else if (type === 'keydown') {
        if (event.key === 'Enter') {
          dispatch(handler, JSON.stringify({ name: element.name, value: element.value }));
        }
      } else {
        dispatch(handler, JSON.stringify({ id: element.id }));
      }
    });
  });
}

const BLOCKED_TAGS = new Set(['script', 'iframe', 'object', 'embed', 'base', 'meta', 'link']);
const UNSAFE_URL = /^(?:javascript|vbscript|data:text\/html)/i;

function sanitizeHtml(html) {
  const doc = new DOMParser().parseFromString(html, 'text/html');
  doc.querySelectorAll([...BLOCKED_TAGS].join(',')).forEach((element) => element.remove());
  doc.querySelectorAll('*').forEach((element) => {
    for (const attribute of [...element.attributes]) {
      const name = attribute.name.toLowerCase();
      const value = attribute.value.trim();
      if (name.startsWith('on') || name === 'srcdoc' || name === 'formaction') {
        element.removeAttribute(attribute.name);
      } else if ((name === 'href' || name === 'src' || name === 'xlink:href') && UNSAFE_URL.test(value)) {
        element.removeAttribute(attribute.name);
      } else if (name === 'style' && /(?:expression\s*\(|url\s*\(\s*['"]?\s*javascript:)/i.test(value)) {
        element.removeAttribute(attribute.name);
      }
    }
  });
  return doc.body.innerHTML;
}

const env = {
  js_random_bytes(out, cap) {
    if (!globalThis.crypto || !crypto.getRandomValues) return 0;
    let offset = 0;
    while (offset < cap) {
      const size = Math.min(cap - offset, 65536);
      crypto.getRandomValues(new Uint8Array(memory.buffer, out + offset, size));
      offset += size;
    }
    return cap;
  },
  js_web_render(pointer, length) {
    ui.app.innerHTML = sanitizeHtml(readString(pointer, length));
    ui.appWrap.hidden = false;
    bindHandlers(ui.app);
    setPanel('canvas');
  },
  js_web_title(pointer, length) {
    document.title = readString(pointer, length);
  },
  js_web_css(pointer, length) {
    let style = document.getElementById('cortex-page-css');
    if (!style) {
      style = document.createElement('style');
      style.id = 'cortex-page-css';
      document.head.append(style);
    }
    style.textContent = readString(pointer, length);
  },
  js_web_route(out, capacity) {
    const route = location.hash.replace(/^#/, '') || '/';
    const bytes = enc.encode(route);
    if (bytes.length > capacity) return 0;
    new Uint8Array(memory.buffer, out, bytes.length).set(bytes);
    return bytes.length;
  },
  js_web_storage_get(keyPointer, keyLength, out, capacity) {
    const value = localStorage.getItem(readString(keyPointer, keyLength));
    if (value === null) return -1;
    const bytes = enc.encode(value);
    if (bytes.length > capacity) return bytes.length;
    new Uint8Array(memory.buffer, out, bytes.length).set(bytes);
    return bytes.length;
  },
  js_web_storage_set(keyPointer, keyLength, valuePointer, valueLength) {
    localStorage.setItem(readString(keyPointer, keyLength), readString(valuePointer, valueLength));
  },
  js_web_fetch(urlPointer, urlLength, okPointer, okLength, errPointer, errLength) {
    const raw = readString(urlPointer, urlLength);
    const ok = readString(okPointer, okLength);
    const err = readString(errPointer, errLength) || ok;
    let url;
    try {
      url = new URL(raw, document.baseURI).href;
    } catch {
      dispatch(err, JSON.stringify({ error: 'invalid URL', url: raw }));
      return;
    }
    fetch(url, { mode: 'cors', credentials: 'same-origin' })
      .then((response) => {
        if (!response.ok) throw new Error(`HTTP ${response.status} ${response.statusText}`);
        return response.text();
      })
      .then((text) => dispatch(ok, text))
      .catch((error) => dispatch(err, JSON.stringify({ error: String(error), url })));
  },
  js_web_request(methodPointer, methodLength, urlPointer, urlLength,
                 headersPointer, headersLength, bodyPointer, bodyLength,
                 timeoutMs, okPointer, okLength, errPointer, errLength) {
    const method = readString(methodPointer, methodLength).toUpperCase();
    const raw = readString(urlPointer, urlLength);
    const ok = readString(okPointer, okLength);
    const err = readString(errPointer, errLength) || ok;
    let headers = {};
    try {
      headers = JSON.parse(readString(headersPointer, headersLength) || '{}');
    } catch {
      dispatch(err, JSON.stringify({ error: 'invalid headers JSON', url: raw }));
      return;
    }
    const body = readString(bodyPointer, bodyLength);
    let url;
    try {
      url = new URL(raw, document.baseURI).href;
    } catch {
      dispatch(err, JSON.stringify({ error: 'invalid URL', url: raw }));
      return;
    }
    const controller = new AbortController();
    const timer = timeoutMs > 0 ? setTimeout(() => controller.abort(), timeoutMs) : 0;
    const init = { method, headers, mode: 'cors', credentials: 'same-origin', signal: controller.signal };
    if (method !== 'GET' && method !== 'HEAD' && body.length > 0) init.body = body;
    fetch(url, init)
      .then(async (response) => {
        if (timer) clearTimeout(timer);
        const text = await response.text();
        const responseHeaders = {};
        response.headers.forEach((value, key) => { responseHeaders[key] = value; });
        dispatch(ok, JSON.stringify({
          status: response.status,
          statusText: response.statusText,
          headers: responseHeaders,
          body: text,
        }));
      })
      .catch((error) => {
        if (timer) clearTimeout(timer);
        dispatch(err, JSON.stringify({
          error: String(error),
          url,
          aborted: error.name === 'AbortError',
        }));
      });
  },
};

/* ---------------- run and output ---------------- */

function showOutput(text, failed) {
  ui.output.textContent = text;
  ui.output.classList.toggle('is-error', Boolean(failed));
  ui.outputEmpty.hidden = text.length > 0;
}

function parseProblems(text) {
  const problems = [];
  for (const line of text.split('\n')) {
    const match = line.match(/^(CTX\d+):\s*(.*?)(?:\s+\/\s+(.*?))?\s*\(line (\d+)\)\s*$/);
    if (!match) continue;
    problems.push({ code: match[1], message: match[2], arabic: match[3] || '', line: Number(match[4]) });
  }
  return problems;
}

function renderProblems(text, failed) {
  const problems = parseProblems(text);
  ui.problems.innerHTML = '';
  if (!problems.length) {
    ui.problemsEmpty.hidden = false;
    ui.badgeProblems.hidden = true;
    return;
  }
  ui.problemsEmpty.hidden = true;
  ui.badgeProblems.hidden = false;
  ui.badgeProblems.textContent = String(problems.length);
  for (const problem of problems) {
    const item = document.createElement('button');
    item.type = 'button';
    item.className = 'problem';
    item.innerHTML =
      `<span class="problem__code">${problem.code}</span>` +
      `<span class="problem__msg">${escapeHtml(problem.message)}</span>` +
      `<span class="problem__line">line ${problem.line}</span>` +
      (problem.arabic ? `<span class="problem__ar" dir="rtl">${escapeHtml(problem.arabic)}</span>` : '');
    item.addEventListener('click', () => jumpToLine(problem.line));
    ui.problems.append(item);
  }
  if (failed) setPanel('problems');
}

function run() {
  if (!wasm) {
    showOutput('The WebAssembly runtime is still loading.', true);
    setStatus('Error', 'error');
    return;
  }
  ui.appWrap.hidden = true;
  ui.app.innerHTML = '';
  ui.screen.hidden = true;
  ui.canvasEmpty.hidden = false;
  const button = $('#run');
  button.classList.add('is-running');
  setStatus('Running…', 'running');

  const started = performance.now();
  const [pointer, length] = alloc(ui.source.value);
  let code = 0;
  try {
    code = wasm.cortex_run_source(pointer, length);
  } catch (error) {
    wasm.cortex_dealloc(pointer, length);
    showOutput(`The runtime crashed: ${error}`, true);
    setStatus('Error', 'error');
    button.classList.remove('is-running');
    return;
  }
  wasm.cortex_dealloc(pointer, length);
  const elapsed = performance.now() - started;
  const text = outputText();

  showOutput(text, Boolean(code));
  setStatus(code ? 'Error' : 'Done', code ? 'error' : 'ok');
  ui.timing.textContent = `${elapsed.toFixed(elapsed < 10 ? 2 : 1)} ms`;
  ui.badgeOutput.hidden = true;
  button.classList.remove('is-running');
  drawCanvas();
  renderProblems(text, Boolean(code));
  renderStats(elapsed);
}

function jumpToLine(line) {
  const lines = ui.source.value.split('\n');
  const index = clamp(line - 1, 0, lines.length - 1);
  let offset = 0;
  for (let i = 0; i < index; i += 1) offset += lines[i].length + 1;
  ui.source.focus();
  ui.source.setSelectionRange(offset, offset + lines[index].length);
  const lineHeight = parseFloat(getComputedStyle(ui.source).lineHeight) || 20;
  ui.source.scrollTop = Math.max(0, index * lineHeight - ui.source.clientHeight / 2);
  syncScroll();
  updateCursor();
}

/* ---------------- derived panels ---------------- */

function renderTokens() {
  const tokens = lex(ui.source.value).filter((token) => token.value.trim().length > 0);
  const rows = tokens.slice(0, 400).map((token, index) =>
    `<tr><td>${index + 1}</td><td>${token.type}</td><td>${escapeHtml(token.value)}</td><td>${token.line}:${token.column}</td></tr>`,
  );
  ui.tokens.innerHTML = rows.join('') || '<tr><td colspan="4">No tokens yet.</td></tr>';
}

function renderOutline() {
  const items = outlineOf(ui.source.value);
  ui.outline.innerHTML = '';
  if (!items.length) {
    ui.outline.innerHTML = '<li class="examples__empty">No functions or classes in this file.</li>';
    return;
  }
  for (const item of items) {
    const row = document.createElement('li');
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'outline__item';
    button.innerHTML =
      `<span class="outline__kind">${item.kind}</span>` +
      `<span class="outline__name">${escapeHtml(item.name)}</span>` +
      `<span class="outline__line">${item.line}</span>`;
    button.addEventListener('click', () => jumpToLine(item.line));
    row.append(button);
    ui.outline.append(row);
  }
}

function renderStats(elapsed) {
  const source = ui.source.value;
  const tokens = lex(source).filter((token) => token.value.trim().length > 0);
  const kinds = tokens.reduce((acc, token) => {
    acc[token.type] = (acc[token.type] || 0) + 1;
    return acc;
  }, {});
  const output = ui.output.textContent || '';
  const rows = [
    ['Lines', lineCount(source), ''],
    ['Characters', source.length, ''],
    ['Tokens', tokens.length, ''],
    ['Keywords', kinds.keyword || 0, ''],
    ['Functions', kinds.function || 0, ''],
    ['Output bytes', enc.encode(output).length, ''],
    ['Last run', elapsed === undefined ? '—' : elapsed.toFixed(2), 'ms'],
    ['Runtime', runtimeBytes ? (runtimeBytes / 1048576).toFixed(1) : '—', 'MB'],
  ];
  ui.stats.innerHTML = rows
    .map(([label, value, unit]) =>
      `<div class="stat"><dt>${label}</dt><dd>${value}${unit ? ` <small>${unit}</small>` : ''}</dd></div>`,
    )
    .join('');
}

const scheduleDerived = debounce(() => {
  renderTokens();
  renderOutline();
  renderStats();
}, 220);

/* ---------------- panels ---------------- */

function setPanel(name) {
  state.panel = name;
  $$('.panel-tab').forEach((tab) => {
    const active = tab.dataset.panel === name;
    tab.classList.toggle('is-active', active);
    tab.setAttribute('aria-selected', String(active));
  });
  $$('[data-panel-body]').forEach((body) => {
    body.hidden = body.dataset.panelBody !== name;
  });
  if (name === 'tokens') renderTokens();
  if (name === 'outline') renderOutline();
  if (name === 'stats') renderStats();
  persist();
}

/* ---------------- find ---------------- */

let findMatches = [];
let findIndex = 0;

function openFind() {
  ui.findbar.hidden = false;
  const selected = ui.source.value.slice(ui.source.selectionStart, ui.source.selectionEnd);
  if (selected && !selected.includes('\n')) ui.findInput.value = selected;
  ui.findInput.focus();
  ui.findInput.select();
  updateFind();
}

function updateFind() {
  const needle = ui.findInput.value;
  findMatches = [];
  if (needle) {
    const haystack = ui.source.value.toLowerCase();
    const target = needle.toLowerCase();
    let from = 0;
    while (findMatches.length < 500) {
      const at = haystack.indexOf(target, from);
      if (at < 0) break;
      findMatches.push(at);
      from = at + target.length;
    }
  }
  findIndex = 0;
  ui.findCount.textContent = needle ? `${findMatches.length ? findIndex + 1 : 0}/${findMatches.length}` : '';
  if (findMatches.length) selectFindMatch();
}

function selectFindMatch() {
  const at = findMatches[findIndex];
  if (at === undefined) return;
  const length = ui.findInput.value.length;
  ui.source.focus();
  ui.source.setSelectionRange(at, at + length);
  const lineHeight = parseFloat(getComputedStyle(ui.source).lineHeight) || 20;
  const line = ui.source.value.slice(0, at).split('\n').length - 1;
  ui.source.scrollTop = Math.max(0, line * lineHeight - ui.source.clientHeight / 2);
  syncScroll();
  updateCursor();
  ui.findCount.textContent = `${findIndex + 1}/${findMatches.length}`;
}

function stepFind(direction) {
  if (!findMatches.length) return;
  findIndex = (findIndex + direction + findMatches.length) % findMatches.length;
  selectFindMatch();
}

function closeFind() {
  ui.findbar.hidden = true;
  ui.source.focus();
}

function gotoLinePrompt() {
  const value = prompt('Go to line');
  const line = Number(value);
  if (Number.isFinite(line) && line > 0) jumpToLine(line);
}

/* ---------------- command palette ---------------- */

const COMMANDS = [
  { id: 'run', title: 'Run the current file', hint: 'Ctrl+Enter', icon: 'i-play', run: () => run() },
  { id: 'new', title: 'New file', hint: 'Ctrl+Alt+N', icon: 'i-plus', run: () => newFile() },
  { id: 'share', title: 'Copy a share link', hint: '', icon: 'i-share', run: () => share() },
  { id: 'download', title: 'Download the current file', hint: 'Ctrl+S', icon: 'i-download', run: () => download() },
  { id: 'theme', title: 'Toggle light and dark theme', hint: 'Ctrl+J', icon: 'i-moon', run: () => toggleTheme() },
  { id: 'explorer', title: 'Toggle the explorer', hint: 'Ctrl+B', icon: 'i-sidebar', run: () => toggleExplorer() },
  { id: 'find', title: 'Find in file', hint: 'Ctrl+F', icon: 'i-search', run: () => openFind() },
  { id: 'goto', title: 'Go to line', hint: 'Ctrl+G', icon: 'i-list', run: () => gotoLinePrompt() },
  { id: 'clear', title: 'Clear the output', hint: '', icon: 'i-refresh', run: () => clearOutput() },
  { id: 'shortcuts', title: 'Keyboard shortcuts', hint: '?', icon: 'i-keyboard', run: () => showShortcuts() },
  { id: 'font-up', title: 'Larger text', hint: '', icon: 'i-gauge', run: () => setFontSize(state.fontSize + 1) },
  { id: 'font-down', title: 'Smaller text', hint: '', icon: 'i-gauge', run: () => setFontSize(state.fontSize - 1) },
];

let paletteItems = [];
let paletteIndex = 0;

function openPalette() {
  ui.palette.hidden = false;
  ui.paletteInput.value = '';
  renderPalette('');
  ui.paletteInput.focus();
}

function closePalette() {
  ui.palette.hidden = true;
}

function renderPalette(query) {
  const needle = query.trim().toLowerCase();
  const commands = COMMANDS.filter((command) => command.title.toLowerCase().includes(needle));
  const examples = EXAMPLES.filter((example) =>
    `${example.title} ${example.group} ${example.blurb}`.toLowerCase().includes(needle),
  );
  paletteItems = [
    ...commands.map((command) => ({ ...command, kind: 'command' })),
    ...examples.map((example) => ({
      id: `example:${example.id}`,
      title: example.title,
      hint: example.group,
      icon: 'i-file',
      kind: 'example',
      run: () => openExample(example.id),
    })),
  ];
  paletteIndex = 0;
  if (!paletteItems.length) {
    ui.paletteList.innerHTML = '<li class="palette__empty">Nothing matches that search.</li>';
    return;
  }
  ui.paletteList.innerHTML = paletteItems
    .map((item, index) =>
      `<li class="palette__item${index === 0 ? ' is-selected' : ''}" role="option" data-index="${index}">` +
      `<svg class="ico"><use href="#${item.icon}"/></svg>` +
      `<span>${escapeHtml(item.title)}</span>` +
      `<small>${escapeHtml(item.hint || '')}</small></li>`,
    )
    .join('');
  $$('.palette__item', ui.paletteList).forEach((element) => {
    element.addEventListener('click', () => {
      const item = paletteItems[Number(element.dataset.index)];
      closePalette();
      if (item) item.run();
    });
  });
}

function movePalette(direction) {
  if (!paletteItems.length) return;
  paletteIndex = (paletteIndex + direction + paletteItems.length) % paletteItems.length;
  $$('.palette__item', ui.paletteList).forEach((element, index) => {
    element.classList.toggle('is-selected', index === paletteIndex);
  });
  const active = $('.palette__item.is-selected', ui.paletteList);
  if (active) active.scrollIntoView({ block: 'nearest' });
}

/* ---------------- shortcuts help ---------------- */

const SHORTCUTS = [
  ['Run the file', ['Ctrl', 'Enter']],
  ['Command palette', ['Ctrl', 'K']],
  ['Find in file', ['Ctrl', 'F']],
  ['Go to line', ['Ctrl', 'G']],
  ['Toggle comment', ['Ctrl', '/']],
  ['Duplicate line', ['Ctrl', 'D']],
  ['Move line up / down', ['Alt', '↑ ↓']],
  ['Indent / outdent', ['Tab', 'Shift+Tab']],
  ['Toggle explorer', ['Ctrl', 'B']],
  ['Toggle theme', ['Ctrl', 'J']],
  ['Download .cortex', ['Ctrl', 'S']],
  ['Copy share link', ['Ctrl', 'Shift', 'C']],
];

function showShortcuts() {
  ui.keys.innerHTML = SHORTCUTS.map(
    ([label, keys]) =>
      `<div class="keys__row"><span>${label}</span><span>${keys.map((key) => `<kbd>${key}</kbd>`).join('')}</span></div>`,
  ).join('');
  ui.shortcutsModal.hidden = false;
}

/* ---------------- chrome actions ---------------- */

function toast(message) {
  const element = document.createElement('div');
  element.className = 'toast';
  element.innerHTML = `<svg class="ico"><use href="#i-check"/></svg><span>${escapeHtml(message)}</span>`;
  ui.toasts.append(element);
  setTimeout(() => {
    element.style.opacity = '0';
    element.style.transition = 'opacity .25s';
    setTimeout(() => element.remove(), 260);
  }, 2400);
}

function toBase64Url(text) {
  const bytes = enc.encode(text);
  let binary = '';
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function fromBase64Url(value) {
  const padded = value.replace(/-/g, '+').replace(/_/g, '/');
  const binary = atob(padded + '='.repeat((4 - (padded.length % 4)) % 4));
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
  return dec.decode(bytes);
}

async function share() {
  const url = new URL(location.href);
  url.search = '';
  url.hash = `s=${toBase64Url(ui.source.value)}`;
  const link = url.toString();
  try {
    await navigator.clipboard.writeText(link);
    toast('Share link copied to the clipboard');
  } catch {
    prompt('Copy this link', link);
  }
  history.replaceState(null, '', url);
}

function download() {
  const tab = activeTab();
  const blob = new Blob([ui.source.value], { type: 'text/plain;charset=utf-8' });
  const link = document.createElement('a');
  link.href = URL.createObjectURL(blob);
  link.download = tab.name || 'main.cortex';
  link.click();
  URL.revokeObjectURL(link.href);
  toast(`Saved ${link.download}`);
}

function clearOutput() {
  showOutput('', false);
  ui.app.innerHTML = '';
  ui.appWrap.hidden = true;
  ui.screen.hidden = true;
  ui.canvasEmpty.hidden = false;
  ui.problems.innerHTML = '';
  ui.problemsEmpty.hidden = false;
  ui.badgeProblems.hidden = true;
  setStatus('Ready');
  ui.timing.textContent = '—';
  ui.source.focus();
}

function setFontSize(size) {
  state.fontSize = clamp(size, 11, 22);
  document.documentElement.style.setProperty('--code-size', `${state.fontSize}px`);
  syncScroll();
  persist();
}

function toggleTheme() {
  state.theme = state.theme === 'light' ? 'dark' : 'light';
  applyTheme();
  persist();
}

function applyTheme() {
  const theme = state.theme === 'light' ? 'light' : 'dark';
  document.documentElement.dataset.theme = theme;
  const meta = $('meta[name="theme-color"]');
  if (meta) meta.content = theme === 'light' ? '#f4f6f9' : '#0a0c10';
}

function closeMobileExplorer() {
  if (!ui.shell.classList.contains('is-mobile-open')) return;
  ui.shell.classList.remove('is-mobile-open');
  const toggle = $('#toggle-explorer');
  if (toggle) toggle.setAttribute('aria-expanded', 'false');
}

function toggleExplorer() {
  if (window.matchMedia('(max-width: 860px)').matches) {
    const open = ui.shell.classList.toggle('is-mobile-open');
    const toggle = $('#toggle-explorer');
    if (toggle) toggle.setAttribute('aria-expanded', String(open));
  } else {
    state.explorer = !state.explorer;
    ui.shell.classList.toggle('is-collapsed', !state.explorer);
  }
  persist();
}

/* ---------------- splitter ---------------- */

function applySplit() {
  document.documentElement.style.setProperty('--split', `${state.split}%`);
}

function wireSplitter() {
  const splitter = $('#splitter');
  let dragging = false;

  const move = (event) => {
    if (!dragging) return;
    const rect = $('.workspace').getBoundingClientRect();
    const narrow = window.matchMedia('(max-width: 860px)').matches;
    const ratio = narrow
      ? ((event.clientY - rect.top) / rect.height) * 100
      : ((event.clientX - rect.left) / rect.width) * 100;
    state.split = clamp(ratio, 22, 82);
    applySplit();
  };

  const stop = () => {
    if (!dragging) return;
    dragging = false;
    document.body.style.cursor = '';
    persist();
  };

  splitter.addEventListener('pointerdown', (event) => {
    dragging = true;
    splitter.setPointerCapture(event.pointerId);
    document.body.style.cursor = window.matchMedia('(max-width: 860px)').matches ? 'row-resize' : 'col-resize';
  });
  splitter.addEventListener('pointermove', move);
  splitter.addEventListener('pointerup', stop);
  splitter.addEventListener('pointercancel', stop);
  splitter.addEventListener('keydown', (event) => {
    const narrow = window.matchMedia('(max-width: 860px)').matches;
    const forward = narrow ? ['ArrowDown', 'ArrowRight'] : ['ArrowRight', 'ArrowDown'];
    const backward = narrow ? ['ArrowUp', 'ArrowLeft'] : ['ArrowLeft', 'ArrowUp'];
    if (!forward.includes(event.key) && !backward.includes(event.key)) return;
    event.preventDefault();
    state.split = clamp(state.split + (forward.includes(event.key) ? 2 : -2), 22, 82);
    applySplit();
    persist();
  });
}

/* ---------------- wiring ---------------- */

function wireEditor() {
  ui.source.addEventListener('input', () => {
    const tab = activeTab();
    if (tab) {
      tab.code = ui.source.value;
      tab.dirty = true;
    }
    refreshEditor();
    persist();
  });
  ui.source.addEventListener('scroll', syncScroll, { passive: true });
  ui.source.addEventListener('click', () => {
    renderGutter();
    updateCursor();
  });
  ui.source.addEventListener('keyup', updateCursor);
  ui.source.addEventListener('select', updateCursor);
  ui.source.addEventListener('keydown', handleEditorKey);
}

function wireChrome() {
  $('#run').addEventListener('click', () => run());
  $('#clear').addEventListener('click', () => clearOutput());
  $('#copy-output').addEventListener('click', async () => {
    const text = ui.output.textContent || '';
    if (!text) {
      toast('There is no output to copy yet');
      return;
    }
    try {
      await navigator.clipboard.writeText(text);
      toast('Output copied');
    } catch {
      prompt('Copy the output', text);
    }
  });
  $('#theme').addEventListener('click', () => toggleTheme());
  $('#share').addEventListener('click', () => share());
  $('#download').addEventListener('click', () => download());
  $('#shortcuts').addEventListener('click', () => showShortcuts());
  $('#open-palette').addEventListener('click', () => openPalette());
  $('#toggle-explorer').addEventListener('click', () => toggleExplorer());
  const scrim = $('#scrim');
  if (scrim) scrim.addEventListener('click', closeMobileExplorer);
  $('#explorer-collapse').addEventListener('click', () => toggleExplorer());
  $('#new-file').addEventListener('click', () => newFile());
  $('#import-file').addEventListener('click', () => $('#file-input').click());
  $('#file-input').addEventListener('change', async (event) => {
    const file = event.target.files && event.target.files[0];
    if (!file) return;
    openBuffer(file.name, await file.text());
    toast(`Opened ${file.name}`);
    event.target.value = '';
  });
  $('#font-up').addEventListener('click', () => setFontSize(state.fontSize + 1));
  $('#font-down').addEventListener('click', () => setFontSize(state.fontSize - 1));
  ui.filter.addEventListener('input', () => renderExamples(ui.filter.value));

  $$('.panel-tab').forEach((tab) => tab.addEventListener('click', () => setPanel(tab.dataset.panel)));

  ui.paletteInput.addEventListener('input', () => renderPalette(ui.paletteInput.value));
  ui.paletteInput.addEventListener('keydown', (event) => {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      movePalette(1);
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      movePalette(-1);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      const item = paletteItems[paletteIndex];
      closePalette();
      if (item) item.run();
    }
  });

  ui.findInput.addEventListener('input', updateFind);
  ui.findInput.addEventListener('keydown', (event) => {
    if (event.key === 'Enter') {
      event.preventDefault();
      stepFind(event.shiftKey ? -1 : 1);
    } else if (event.key === 'Escape') {
      event.preventDefault();
      closeFind();
    }
  });
  $('#find-next').addEventListener('click', () => stepFind(1));
  $('#find-prev').addEventListener('click', () => stepFind(-1));
  $('#find-close').addEventListener('click', () => closeFind());

  $$('[data-close]').forEach((element) =>
    element.addEventListener('click', () => {
      const target = element.dataset.close;
      if (target === 'palette') closePalette();
      if (target === 'shortcuts-modal') ui.shortcutsModal.hidden = true;
    }),
  );

  document.addEventListener('keydown', (event) => {
    const mod = event.ctrlKey || event.metaKey;
    const typing = ['INPUT', 'TEXTAREA'].includes(document.activeElement && document.activeElement.tagName);
    if (event.key === 'Escape') {
      if (!ui.palette.hidden) return closePalette();
      if (!ui.shortcutsModal.hidden) return (ui.shortcutsModal.hidden = true);
      if (!ui.findbar.hidden) return closeFind();
      return closeMobileExplorer();
    }
    if (mod && (event.key === 'k' || event.key === 'K')) {
      event.preventDefault();
      openPalette();
      return;
    }
    if (mod && (event.key === 'b' || event.key === 'B')) {
      event.preventDefault();
      toggleExplorer();
      return;
    }
    if (mod && (event.key === 'j' || event.key === 'J')) {
      event.preventDefault();
      toggleTheme();
      return;
    }
    if (mod && (event.key === 's' || event.key === 'S')) {
      event.preventDefault();
      download();
      return;
    }
    if (mod && event.shiftKey && (event.key === 'c' || event.key === 'C')) {
      event.preventDefault();
      share();
      return;
    }
    if (!typing && event.key === '?') {
      event.preventDefault();
      showShortcuts();
    }
  });

  window.addEventListener('resize', applySplit);
}

/* ---------------- boot ---------------- */

async function boot() {
  applyTheme();
  setFontSize(state.fontSize);
  applySplit();
  ui.shell.classList.toggle('is-collapsed', !state.explorer);
  setPanel(state.panel || 'output');

  const saved = storage.get('workspace', null);
  const params = new URLSearchParams(location.search);
  const shared = location.hash.match(/^#s=(.+)$/);

  if (saved && Array.isArray(saved.tabs) && saved.tabs.length) {
    state.tabs = saved.tabs.map((tab) => ({ id: ++tabSeq, name: tab.name, code: tab.code, dirty: false }));
    state.active = clamp(saved.active || 0, 0, state.tabs.length - 1);
  } else {
    state.tabs = [{ id: ++tabSeq, ...DEFAULT_TAB, dirty: false }];
    state.active = 0;
  }

  ui.source.value = activeTab().code;
  renderTabs();
  refreshEditor();
  syncScroll();
  renderExamples();
  wireEditor();
  wireChrome();
  wireSplitter();

  try {
    const response = await fetch('cortex.wasm');
    if (!response.ok) throw new Error(`cannot load cortex.wasm (${response.status})`);
    const buffer = await response.arrayBuffer();
    runtimeBytes = buffer.byteLength;
    ui.memory.textContent = `${(runtimeBytes / 1048576).toFixed(1)} MB`;
    const { instance } = await WebAssembly.instantiate(buffer, { env });
    wasm = instance.exports;
    memory = wasm.memory;
    ui.source.focus();
  } catch (error) {
    showOutput(`Could not start the Cortex runtime.\n${error}`, true);
    setStatus('Error', 'error');
    return;
  }

  if (params.get('example')) {
    await openExample(params.get('example'));
    return;
  }
  if (shared) {
    try {
      openBuffer('shared.cortex', fromBase64Url(shared[1]));
      setStatus('Shared code loaded — press Run to execute');
      toast('Shared code loaded. Review it, then press Run.');
      return;
    } catch {
      toast('That share link could not be decoded');
    }
  }
  if (saved) toast('Restored your last session');
}

boot();
