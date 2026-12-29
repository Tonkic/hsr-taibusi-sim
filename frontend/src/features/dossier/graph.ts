import type {Profile} from '../../api/schema.ts'
export type Trace = Profile['traces'][number]
type XY = [number,number]

// Anchors describe placement, not prerequisites. Edges always come from pre_points.
export function graph(traces:Trace[]){
  const byId=new Map(traces.map(t=>[t.id,t]))
  const edges=traces.flatMap(to=>to.links.flatMap(id=>{
    const from=byId.get(id)
    return from?[{from,to}]:[]
  }))
  const has=(a:number,b:number)=>edges.some(({from,to})=>from.point===a&&to.point===b)
  const pos:Record<number,XY>={6:[22,21],7:[78,21],8:[50,79],9:[50,7],
    10:[10,36],11:[9,53],12:[21,68],13:[90,36],14:[91,53],15:[79,68],
    16:[50,92],17:[32,92],18:[68,92]}
  if(has(9,12)) pos[9]=[50,66]
  if(has(10,12)) Object.assign(pos,{10:[14,36],11:[7,53],12:[22,63],13:[86,36],14:[93,53],15:[78,63]})
  if(has(8,17)) Object.assign(pos,{16:[34,90],17:[66,90],18:has(9,18)?[66,8]:[50,93]})
  if(has(17,18)) Object.assign(pos,{8:[26,80],16:[42,92],17:[60,92],18:[76,80]})
  if(has(6,11)) Object.assign(pos,{6:[12,39],11:[20,21],12:[12,59],10:[34,9]})
  if(has(6,13)) Object.assign(pos,{6:[12,40],7:[88,40],10:[31,10],11:[69,10],12:[14,21],13:[14,59],14:[86,21],15:[86,59]})
  const core=traces.filter(t=>t.point<=5||t.point>18)
  core.forEach((t,i)=>{
    const angle=i*2*Math.PI/core.length
    pos[t.point]=[50+20*Math.sin(angle),41-20*Math.cos(angle)]
  })
  return {pos,edges}
}

export function lineage(traces:Trace[],selected:Trace){
  const ids=new Set([selected.id])
  const pending=[selected]
  while(pending.length){
    for(const id of pending.pop()!.links){
      const node=traces.find(t=>t.id===id)
      if(node && !ids.has(id)){ids.add(id);pending.push(node)}
    }
  }
  return ids
}
