#!/usr/bin/env node
// Generate the IDE's CSS variables from brand/tokens.json.
// Usage: node scripts/brand-css.mjs [--check]
import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const tokensPath = join(root, 'brand/tokens.json')
const cssPath = join(root, 'ide/src/index.css')
const START = '  /* brand:tokens:start */'
const END = '  /* brand:tokens:end */'

const name = (key) =>
  key.replace(/([a-z])([A-Z])/g, '$1-$2').replace(/([a-zA-Z])([0-9])/g, '$1-$2').toLowerCase()

const tokens = JSON.parse(readFileSync(tokensPath, 'utf8'))
const block = [
  START,
  ...Object.entries(tokens).map(([key, value]) => `  --${name(key)}: ${value};`),
  END,
].join('\n')

const css = readFileSync(cssPath, 'utf8')
const start = css.indexOf(START)
const end = css.indexOf(END)
if (start < 0 || end < start) {
  console.error('brand-css: markers are missing from ide/src/index.css')
  process.exit(1)
}
const next = css.slice(0, start) + block + css.slice(end + END.length)
if (process.argv.includes('--check')) {
  if (next !== css) {
    console.error('brand-css: ide/src/index.css is out of date; run npm --prefix ide run brand:css')
    process.exit(1)
  }
  console.log('brand-css: tokens are in sync')
} else {
  writeFileSync(cssPath, next)
  console.log(`brand-css: wrote ${Object.keys(tokens).length} tokens`)
}
