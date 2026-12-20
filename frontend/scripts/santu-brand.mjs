import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const source = new URL('../src/lib/santuTokens.json', import.meta.url);
const target = new URL('../src/css/santu-brand.css', import.meta.url);
const tokens = JSON.parse(readFileSync(source, 'utf8'));
const vars = (roles) => Object.entries(roles).map(([key, value]) => `--santu-${key}:${value}`).join(';');
const result = '/* Generated from santuTokens.json; do not edit values by hand. */\n'
  + `.santu-shell{${vars(tokens.light)};${vars(tokens.radii)}}\n`
  + `body.theme-dark .santu-shell{${vars(tokens.dark)}}\n`;
if (process.argv.includes('--check')) {
  if (readFileSync(target, 'utf8') !== result) {
    console.error(`${fileURLToPath(target)} is out of date`);
    process.exitCode = 1;
  }
} else {
  writeFileSync(target, result);
}
