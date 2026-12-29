export type Images = {party:Map<string,string>;enemy:Map<string,string>}

export function officialUrl(url:unknown):url is string {
  return typeof url==='string' && /^https:\/\/upload-static\.hoyoverse\.com\/(hoyowiki|hoyolab-wiki)\//.test(url)
}

export function imageMap(data:unknown) {
  const map=new Map<string,string>()
  if (!data || typeof data!=='object' || !('items' in data) || !data.items || typeof data.items!=='object') return map
  for(const [key,item] of Object.entries(data.items)) {
    if (!item || typeof item!=='object') continue
    const {source,url,sha256}=item
    // Never load the upstream URL. It is provenance metadata only.
    if (source && source!=='HoYoWiki') continue
    if (url && !officialUrl(url)) continue
    if (!url && source!=='HoYoWiki') continue
    if (typeof sha256==='string' && /^[a-f0-9]{64}$/.test(sha256)) map.set(key,`/avatars/${sha256}.png`)
  }
  return map
}
