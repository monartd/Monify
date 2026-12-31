// The inline script runs against a fake WebKit bridge and SDK. No HTTP server or credentials.
import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import vm from 'node:vm'

const html = fs.readFileSync(new URL('../assets/Player.html', import.meta.url), 'utf8')
const code = html.split('<script>')[1].split('</script>')[0].replace('__VOLUME__', '0.6')
function load({ allow = true, connect = true, native = true, media = true, overrides = {} } = {}) {
  const events = [], handlers = {}, calls = []
  const elements = { prompt: { hidden: true }, activate: {}, hint: {}, cancel: {} }
  let next, tick, now=0
  let opts, closed = false, requests = 0
  const studio = {
    async postMessage(value) {
      if (value === 'token') {
        requests++
        if (!allow) throw new Error('unavailable')
        return 'sample-access'
      }
      if (value === 'media-state') {
        calls.push('media-state')
        return typeof media === 'function' ? media() : media
      }
      events.push(JSON.parse(value))
      return true
    }
  }
  const sandbox = {
    performance: { now: () => now },
    document: { getElementById: id => elements[id] },
    window: {
      __monifyWebKit: native,
      setTimeout(fn) { tick=fn;return 1 },
      clearTimeout() { tick=undefined },
      webkit: { messageHandlers: { studio } },
      addEventListener(k, f) { handlers[k] = f }
    },
    Spotify: { Player: class {
      constructor(o) { opts = o; Object.assign(this,overrides) }
      addListener(k, f) { handlers[k] = f }
      getCurrentState(){return Promise.resolve(next)}
      async setVolume(value) { calls.push(['volume', value]) }
      async activateElement() { calls.push('activate') }
      async pause() { calls.push('pause') }
      async resume() { calls.push('resume') }
      disconnect() { closed = true }
      connect() { return Promise.resolve(connect) }
    }}
  }
  vm.runInNewContext(code, sandbox)
  assert.equal(opts, undefined)
  sandbox.window.onSpotifyWebPlaybackSDKReady()
  return {
    async poll(value,elapsed=1000){
      now+=elapsed
      next=value
      const fn=tick
      tick=undefined
      await fn?.()
    },
    polling: () => tick !== undefined,
    events, opts, handlers, calls, elements, audio: sandbox.window.monifyAudio,
    isClosed: () => closed, requests: () => requests
  }
}

test('only the SDK requests tokens, via a native message', async () => {
  assert.ok(html.includes('src="https://sdk.scdn.co/spotify-player.js"'))
  assert.doesNotMatch(code, /fetch\(|XMLHttpRequest|location\.|localStorage|sessionStorage/)
  const s = load()
  assert.equal(s.opts.name, 'Monify')
  assert.equal(s.opts.volume, 0.6)
  assert.equal(s.requests(), 0)
  assert.equal(await new Promise(resolve => s.opts.getOAuthToken(resolve)), 'sample-access')
  assert.equal(s.requests(), 1)
  assert.deepEqual(s.events, [])
})
test('device, state, empty and disconnect use the WebKit bridge', () => {
  const s = load()
  s.handlers.ready({ device_id: 'test-42' })
  s.handlers.player_state_changed({
    track_window: { current_track: { id: 't', name: 'Parça', artists: [{ name: 'Örnek' }], album: { images: [] } } },
    paused: false, duration: 90000, position: 234, shuffle: true, repeat_mode: 1
  })
  s.handlers.player_state_changed(null)
  s.handlers.not_ready({})
  s.handlers.pagehide()
  assert.deepEqual(s.events, [
    { type: 'ready', device_id: 'test-42' },
    { type: 'state', item: { type: 'track', id: 't', name: 'Parça', artists: [{ name: 'Örnek' }],
      album: { images: [] }, duration_ms: 90000 }, paused: false, position: 234, shuffle: true, repeat: 1 },
    { type: 'empty' }, { type: 'closed' }
  ])
  assert.ok(s.isClosed())
})
test('spoken URI survives incomplete SDK track metadata', () => {
  for (const type of ['episode','chapter']) {
    const s = load()
    s.handlers.player_state_changed({
      track_window: { current_track: { uri: 'spotify:'+type+':ABC', name:'Bölüm', images:[{url:'cover'}] } },
      paused: true, duration: 80000, position: 500
    })
    assert.deepEqual(s.events[0].item, { type, id:'ABC', name:'Bölüm', images:[{url:'cover'}], duration_ms:80000 })
  }
})
test('SDK error details stay out of messages', () => {
  const errors = ['initialization_error', 'authentication_error', 'account_error', 'autoplay_failed', 'playback_error']
  for (const kind of errors){
    const s = load()
    s.handlers[kind]({ message: 'private detail' })
    assert.deepEqual(s.events, [{ type: kind }])
  }
})
test('failure to get a token and setup failure reach the native app', async () => {
  const s = load({ allow: false, connect: false })
  let called = false
  await s.opts.getOAuthToken(() => { called = true })
  assert.equal(called, false)
  assert.deepEqual(s.events, [{ type: 'initialization_error' }, { type: 'authentication_error' }])
})
test('position comes from SDK samples and stops polling on pause', async()=>{
 const s=load()
 const state={track_window:{current_track:{id:'x'}},position:100,paused:false}
 s.handlers.player_state_changed(state)
 await s.poll(state)
 await s.poll({...state,position:1550,paused:true})
 await s.poll(state)
 assert.deepEqual(s.events.map(e=>e.position),[100,100,1550])
})

const playing = {track_window:{current_track:{id:'x'}},position:100,paused:false}
test('loading is not a playing sample and stuck loading times out', async () => {
  const s=load()
  const loading={...playing,loading:true}
  s.handlers.player_state_changed(loading)
  await s.poll(loading,8000)
  assert.deepEqual(s.events,[])
  await s.poll(loading)
  assert.deepEqual(s.events,[{type:'stalled',id:'x'}])
  assert.equal(s.polling(),false)
  const resumed=load()
  resumed.handlers.player_state_changed(loading)
  await resumed.poll(playing)
  assert.equal(resumed.events.at(-1).type,'state')
})
test('a frozen SDK position stops playback, including late samples until retried', async () => {
  const s=load()
  s.handlers.player_state_changed(playing)
  await s.poll(playing,9000)
  s.handlers.player_state_changed(playing)
  s.handlers.player_state_changed({...playing,paused:true})
  assert.deepEqual(s.calls,['pause'])
  assert.deepEqual(s.events.map(e=>e.type),['state','stalled'])
  assert.equal(s.polling(),false)
  s.audio.dismiss()
  s.handlers.player_state_changed(playing)
  assert.equal(s.polling(),true)
})
test('the WebKit renderer is checked after grace and must miss twice', async () => {
  const s=load({media:false})
  s.handlers.player_state_changed(playing)
  await s.poll({...playing,position:5000},5000)
  assert.deepEqual(s.calls,[])
  await s.poll({...playing,position:6000})
  assert.deepEqual(s.calls,['media-state'])
  assert.equal(s.events.at(-1).type,'state')
  await s.poll({...playing,position:7000})
  assert.deepEqual(s.events.at(-1),{type:'media_inactive',id:'x'})
  assert.deepEqual(s.calls,['media-state','media-state','pause'])
  assert.equal(s.polling(),false)
})
test('out-of-order WebKit results and SDK polls never revive a paused track', async () => {
  let answer,resolvePoll
  const s=load({media:()=>new Promise(resolve=>{answer=resolve})})
  s.handlers.player_state_changed(playing)
  await s.poll({...playing,position:6000},6000)
  const pending=s.poll(new Promise(resolve=>{resolvePoll=resolve}))
  s.handlers.player_state_changed({...playing,paused:true})
  resolvePoll(playing)
  answer(false)
  await pending
  assert.equal(s.events.at(-1).paused,true)
  assert.equal(s.polling(),false)
})
test('browser skips WK probes and resumes only on fresh playback after a stall', async () => {
  const s=load({native:false})
  s.handlers.player_state_changed(playing)
  await s.poll(playing,9000)
  s.handlers.player_state_changed(playing)
  assert.deepEqual(s.calls,['pause'])
  assert.equal(s.polling(),false)
  s.handlers.player_state_changed({...playing,paused:true})
  s.handlers.player_state_changed(playing)
  assert.equal(s.polling(),true)
  await s.poll(playing,9000)
  s.handlers.player_state_changed({...playing,track_window:{current_track:{id:'y'}}})
  assert.equal(s.polling(),true)
})
test('activation runs inside a click, resumes once, and dismisses the prompt', async () => {
  const s=load()
  s.handlers.autoplay_failed()
  s.handlers.player_state_changed(playing)
  assert.equal(s.elements.prompt.hidden,false)
  assert.equal(s.polling(),false)
  assert.deepEqual(s.calls,[])
  const activating=s.elements.activate.onclick()
  assert.deepEqual(s.calls,['activate'])
  await s.elements.activate.onclick()
  await activating
  assert.deepEqual(s.calls,['activate','resume'])
  assert.equal(s.elements.prompt.hidden,true)
  assert.deepEqual(s.events.map(e=>e.type),['autoplay_failed','activated','empty'])
})
test('failed activation is retryable, cancel invalidates pending activation and stale state', async () => {
  let attempt=0
  const s=load({overrides:{async activateElement(){ if(!attempt++)throw new Error('test') }}})
  s.handlers.autoplay_failed()
  await s.elements.activate.onclick()
  assert.equal(s.elements.prompt.hidden,false)
  assert.equal(s.elements.activate.disabled,false)
  const retry=s.elements.activate.onclick()
  s.elements.cancel.onclick()
  await retry
  s.handlers.player_state_changed(playing)
  assert.deepEqual(s.calls,['pause'])
  assert.deepEqual(s.events.map(e=>e.type),['autoplay_failed','activation_cancelled'])
  assert.equal(s.elements.prompt.hidden,true)
  assert.equal(s.polling(),false)
})
test('native dismissal and escape remove the activation prompt', () => {
  const s=load()
  s.handlers.autoplay_failed()
  s.audio.dismiss()
  assert.equal(s.elements.prompt.hidden,true)
  s.handlers.autoplay_failed()
  s.handlers.keydown({key:'Escape'})
  assert.equal(s.elements.prompt.hidden,true)
  assert.equal(s.events.at(-1).type,'activation_cancelled')
})
test('volume is applied to the SDK device only with sanitized errors', async () => {
  const s=load()
  for(const value of [NaN,-1,0.75,5])await s.audio.volume(value)
  assert.deepEqual(s.calls,[['volume',0],['volume',0.75],['volume',1]])
  const failed=load({overrides:{async setVolume(){throw new Error('private detail')}}})
  await failed.audio.volume(0.3)
  assert.deepEqual(failed.events,[{type:'volume_error'}])
})

test('reconnected SDK accepts fresh playback after not_ready', () => {
  const s=load()
  s.handlers.not_ready({})
  s.handlers.player_state_changed(playing)
  s.handlers.ready({device_id:'new'})
  s.handlers.player_state_changed(playing)
  assert.deepEqual(s.events.map(e=>e.type),['closed','ready','state'])
})

test('SDK fades only at a queued boundary and restores the chosen volume',async()=>{
  const s=load()
  const state=(id,position,next=true)=>({
    track_window:{current_track:{id},next_tracks:next?[{id:'b'}]:[]},
    paused:false,position,duration:60000
  })
  const level=()=>s.calls.at(-1)[1]
  s.audio.transition(3000)
  s.handlers.player_state_changed(state('a',59000,false))
  assert.equal(s.calls.length,0)
  await s.poll(state('a',58500))
  assert.ok(level()>0 && level()<0.6)
  await s.poll(state('a',59998))
  assert.ok(level()<0.1)
  await s.poll(state('b',500,false))
  assert.ok(level()>0.1 && level()<0.6)
  await s.audio.volume(0.4)
  await s.poll(state('b',12000,false))
  assert.equal(level(),0.4)
  await s.poll(state('b',59000))
  await s.poll({...state('b',59000),paused:true})
  assert.equal(level(),0.4)
  s.handlers.player_state_changed(state('b',59000))
  await Promise.resolve()
  s.audio.transition(0)
  await new Promise(resolve=>setImmediate(resolve))
  assert.equal(level(),0.4)
})
test('a muted device stays muted through an automatic transition',async()=>{
  const s=load({native:false,overrides:{async getVolume(){return 0}}})
  s.audio.transition(1000)
  s.handlers.player_state_changed({track_window:{current_track:{id:'a'},next_tracks:[{id:'b'}]},
    paused:false,position:59900,duration:60000})
  await new Promise(resolve=>setImmediate(resolve))
  await s.poll({track_window:{current_track:{id:'b'}},paused:false,position:200,duration:60000})
  await s.poll({track_window:{current_track:{id:'b'}},paused:false,position:1600,duration:60000})
  assert.ok(s.calls.length>0)
  assert.ok(s.calls.every(call=>call[1]===0))
})
