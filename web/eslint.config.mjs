// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { fileURLToPath } from 'node:url'

import { includeIgnoreFile } from '@eslint/compat'
import exbotanical from '@exbotanical/eslint-config'

const gitignore = fileURLToPath(new URL('../.gitignore', import.meta.url))

export default exbotanical(
  { vue: true, typescript: { tsconfigPath: './tsconfig.app.json' } },
  // The root ignore file anchors its patterns, such as /web/dist/, at the repository root.
  { ...includeIgnoreFile(gitignore), basePath: '..' },
  // Vue escapes interpolated text; v-html would render a file name or tag as markup.
  { rules: { 'vue/no-v-html': 'error' } },
  // The API's field names are snake_case, as the Rust server names them.
  { rules: { camelcase: ['error', { properties: 'never', ignoreImports: true }] } },
)
