import { mount } from 'svelte'
import App from './app/App.svelte'
import { ApiClient } from './api/client.ts'
import './design/base.css'
import './features/battle/battle.css'

const target = document.getElementById('app')!
async function start() {
  const api = (import.meta.env.DEV && import.meta.env.MODE === 'mock') || import.meta.env.MODE === 'demo'
    ? (await import('../tests/mock/dev.ts')).development() : new ApiClient()
  target.replaceChildren()
  mount(App,{target,props:{api}})
}
start().catch(()=>{target.textContent = '前端资源加载失败，请检查本地文件后刷新。'})
