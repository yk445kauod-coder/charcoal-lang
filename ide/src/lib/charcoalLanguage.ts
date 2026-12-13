import type { Monaco } from '@monaco-editor/react'

const KEYWORDS = [
  'show', 'if', 'elif', 'else', 'otherwise', 'then', 'repeat', 'time',
  'times', 'while', 'loop', 'for', 'each', 'in', 'from', 'to', 'func',
  'fn', 'function', 'method', 'class', 'extends', 'return', 'break',
  'continue', 'input', 'try', 'catch', 'throw', 'raise', 'match', 'set', 'let',
  'be', 'is', 'not', 'greater', 'more', 'than', 'less', 'at', 'least',
  'most', 'equals', 'and', 'or', 'async', 'use', 'true', 'false', 'null',
]

const NATIVES = [
  'len', 'str', 'int', 'float', 'bool', 'type', 'abs', 'min', 'max',
  'range', 'print', 'matches', 'find', 'replace', 'assert', 'assert_eq',
]

const SNIPPETS: Record<string, string> = {
  'Hello world': 'show "Hello, CharCoal!"\n',
  Function:
    'func ${1:name} ${2:arg} {\n  show ${2:arg}\n  return ${2:arg}\n}\n',
  Class:
    'class ${1:Person} {\n  method init name {\n    me.name = name\n  }\n\n  method greet {\n    show "Hi " + me.name\n  }\n}\n',
  'Try / catch':
    'try {\n  ${1:show 1 / 0}\n} catch err {\n  show "caught: " + err\n}\n',
  Match:
    'match ${1:value} {\n  ${2:1}: show "one"\n  else: show "other"\n}\n',
  Loop: 'for i from 1 to ${1:3} {\n  show i\n}\n',
  Test: 'assert_eq(${1:1 + 1}, ${2:2})\n',
}

export function registerCharcoal(monaco: Monaco) {
  monaco.languages.register({ id: 'charcoal', extensions: ['.coal'] })

  monaco.languages.setLanguageConfiguration('charcoal', {
    comments: { lineComment: '#' },
    brackets: [
      ['{', '}'],
      ['[', ']'],
      ['(', ')'],
    ],
    autoClosingPairs: [
      { open: '{', close: '}' },
      { open: '[', close: ']' },
      { open: '(', close: ')' },
      { open: '"', close: '"' },
    ],
    surroundingPairs: [
      { open: '{', close: '}' },
      { open: '[', close: ']' },
      { open: '(', close: ')' },
      { open: '"', close: '"' },
    ],
    indentationRules: {
      increaseIndentPattern: /(\{|\bthen\b|\belse\b|\bcatch\b|\bmatch\b)\s*$/,
      decreaseIndentPattern: /^\s*\}/,
    },
  })

  monaco.languages.setMonarchTokensProvider('charcoal', {
    defaultToken: '',
    tokenPostfix: '.coal',
    keywords: KEYWORDS,
    builtins: NATIVES,
    operators: [
      '=', '>', '<', '!', '~', '?', ':', '==', '<=', '>=', '!=', '&&',
      '||', '++', '--', '+', '-', '*', '/', '&', '|', '^', '%', '<<', '>>',
    ],
    symbols: /[=><!~?:&|+\-*/^%]+/,
    escapes: /\\(?:[abfnrtv\\"']|x[0-9A-Fa-f]{1,4}|u[0-9A-Fa-f]{4})/,
    tokenizer: {
      root: [
        [/[a-zA-Z_][\w]*/, {
          cases: {
            '@keywords': 'keyword',
            '@builtins': 'type.identifier',
            '@default': 'identifier',
          },
        }],
        { include: '@whitespace' },
        [/[{}()[\]]/, '@brackets'],
        [/[<>](?!@symbols)/, '@brackets'],
        [/@symbols/, {
          cases: {
            '@operators': 'operator',
            '@default': '',
          },
        }],
        [/\d*\.\d+([eE][-+]?\d+)?/, 'number.float'],
        [/0[xX][0-9a-fA-F]+/, 'number.hex'],
        [/\d+/, 'number'],
        [/[;,.]/, 'delimiter'],
        [/"([^"\\]|\\.)*$/, 'string.invalid'],
        [/"/, 'string', '@string'],
        [/'[^\\']'/, 'string'],
        [/'/, 'string.invalid'],
      ],
      whitespace: [
        [/[ \t\r\n]+/, ''],
        [/#.*$/, 'comment'],
      ],
      string: [
        [/[^\\"]+/, 'string'],
        [/@escapes/, 'string.escape'],
        [/\\./, 'string.escape.invalid'],
        [/"/, 'string', '@pop'],
      ],
    },
  } as never)

  monaco.editor.defineTheme('charcoal', {
    base: 'vs-dark',
    inherit: true,
    rules: [
      { token: 'keyword', foreground: 'ff8a4c', fontStyle: 'bold' },
      { token: 'type.identifier', foreground: '7dd3fc' },
      { token: 'identifier', foreground: 'e7e5e4' },
      { token: 'string', foreground: 'a7f3d0' },
      { token: 'number', foreground: 'fcd34d' },
      { token: 'comment', foreground: '78716c', fontStyle: 'italic' },
      { token: 'operator', foreground: 'f5b27a' },
      { token: 'delimiter', foreground: 'a8a29e' },
    ],
    colors: {
      'editor.background': '#0c0a09',
      'editor.foreground': '#e7e5e4',
      'editorLineNumber.foreground': '#57534e',
      'editorLineNumber.activeForeground': '#fb923c',
      'editorCursor.foreground': '#fb923c',
      'editor.selectionBackground': '#7c2d1255',
      'editor.inactiveSelectionBackground': '#44403c55',
      'editor.lineHighlightBackground': '#1c1917',
      'editorIndentGuide.background1': '#292524',
      'editorIndentGuide.activeBackground1': '#57534e',
      'editorWidget.background': '#1c1917',
      'editorSuggestWidget.background': '#1c1917',
      'editorSuggestWidget.border': '#44403c',
      'editorSuggestWidget.selectedBackground': '#7c2d12',
      'editorError.foreground': '#f87171',
      'editorWarning.foreground': '#fbbf24',
    },
  })

  monaco.languages.registerCompletionItemProvider('charcoal', {
    provideCompletionItems: () => {
      const suggestions = [
        ...KEYWORDS.map((keyword) => ({
          label: keyword,
          kind: monaco.languages.CompletionItemKind.Keyword,
          insertText: keyword,
        })),
        ...NATIVES.map((native) => ({
          label: native,
          kind: monaco.languages.CompletionItemKind.Function,
          insertText: `${native}(\${1})`,
          insertTextRules:
            monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
          detail: 'CharCoal native',
        })),
        ...Object.entries(SNIPPETS).map(([label, insertText]) => ({
          label,
          kind: monaco.languages.CompletionItemKind.Snippet,
          insertText,
          insertTextRules:
            monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
          detail: 'CharCoal snippet',
        })),
      ]
      return { suggestions }
    },
  })
}
