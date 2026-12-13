import { mount } from 'svelte'
import './app.css'
import App from './App.svelte'
import { i18n } from './lib/i18n.svelte'

await i18n.use(i18n.remembered()).catch((e) => console.error('could not load the language', e))

export default mount(App, { target: document.getElementById('app')! })
