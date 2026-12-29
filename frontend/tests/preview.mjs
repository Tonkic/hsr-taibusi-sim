// Serve a standalone fixture bundle, never the source tree or the local data bridge.
import {build, preview} from 'vite'
import {resolve} from 'node:path'

const {CODESPACE_NAME:name, GITHUB_CODESPACES_PORT_FORWARDING_DOMAIN:domain} = process.env
const port = 15174
const allowedHosts = name && domain ? [`${name}-${port}.${domain}`] : []
const outDir = resolve('node_modules/.vite/star-demo')
await build({mode:'demo', publicDir:false, build:{outDir,emptyOutDir:true}})
const server = await preview({configFile:false,publicDir:false,build:{outDir},
  preview:{host:'127.0.0.1',port,strictPort:true,cors:false,allowedHosts}})
server.printUrls()
