// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

import { createApp } from 'vue'

import './styles/tokens.css'
import './styles/base.css'

import App from './App.vue'

createApp(App, {
  fetcher: globalThis.fetch.bind(globalThis),
  clipboard: globalThis.navigator.clipboard,
}).mount('#app')
