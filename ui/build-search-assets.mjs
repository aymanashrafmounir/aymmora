import { copyFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { build } from 'esbuild';

const sqlite = new URL('../node_modules/@sqlite.org/sqlite-wasm/dist/', import.meta.url);
const app = new URL('../app/', import.meta.url);
await Promise.all([
  copyFile(new URL('index.mjs', sqlite), new URL('catalog-sqlite.js', app)),
  copyFile(new URL('sqlite3.wasm', sqlite), new URL('sqlite3.wasm', app)),
  build({
    stdin: {
      contents: 'export { parseBlob } from "music-metadata";',
      resolveDir: fileURLToPath(new URL('..', import.meta.url))
    },
    bundle: true,
    minify: true,
    format: 'esm',
    target: 'es2022',
    outfile: 'app/catalog-audio-tags.js'
  })
]);
