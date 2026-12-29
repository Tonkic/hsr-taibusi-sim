import { defineConfig, type Connect } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { resolve } from 'node:path'
import { bridge } from './dev/bridge.ts'
import { media } from './dev/media.ts'
import { dossier } from './dev/dossier.ts'
import {paths} from './src/design/icons.ts'
import {notes} from './src/features/dossier/traceText.ts'
import {tiers} from './src/features/dossier/setText.ts'

const textFile='assets/dossier-text.json'
const reference=JSON.stringify({notes,tiers})
const symbols=Object.entries(paths).map(([name,d])=>`<path id="icon-${name}" d="${d}"/>`).join('')

export default defineConfig(({mode})=>{
  function configure({middlewares}:{middlewares:Connect.Server}) {
    middlewares.use((req,res,next)=>{
      if(req.url!=='/'+textFile||req.method!=='GET')return next()
      res.setHeader('Content-Type','application/json');res.end(reference)
    })
    middlewares.use(media())
    middlewares.use(dossier())
    if (mode!=='mock') middlewares.use(bridge)
  }
  return {
    plugins: [svelte({compilerOptions:{discloseVersion:false,cssHash:({css,hash})=>'s'+hash(css)}}),{name:'local-workbench',configureServer:configure,configurePreviewServer:configure,
      transformIndexHtml:html=>html.replace('<div id="app">',`<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>${symbols}</defs></svg><div id="app">`),
      generateBundle(){this.emitFile({type:'asset',fileName:textFile,source:reference})}
    }],
    // Keep the battle entry independent of the lazy workshop and its Svelte bindings.
    build: {modulePreload:{polyfill:false},rollupOptions:{output:{onlyExplicitManualChunks:true,manualChunks(id){
      if (/\/src\/features\/(inventory\/|dossier\/(?!Archive\.svelte)|Tools\.svelte)|\/bindings\/universal\.js$/.test(id)) return 'workshop'
    }}}},
    server: {
      host: '127.0.0.1', port: 15173, strictPort: true, cors: false,
      fs: { allow: [process.cwd(), ...(mode==='mock'?[resolve('../contracts/v1/examples/demo.json')]:[])] }
    },
    preview: {host:'127.0.0.1',port:15175,strictPort:true,cors:false}
  }
})
