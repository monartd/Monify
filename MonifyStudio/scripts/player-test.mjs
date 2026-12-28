// The inline script runs against a fake WebKit bridge and SDK. No HTTP server or credentials.
import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import vm from 'node:vm'

const html = fs.readFileSync(new URL('../assets/Player.html', import.meta.url), 'utf8')
const code = html.split('<script>')[1].split('</script>')[0].replace('__VOLUME__', '0.6')
function load({ allow = true, connect = true } = {}) {
  const events = [], handlers = {}
  let next, tick;
  let opts, closed = false, requests = 0
  const studio = {
    async postMessage(value) {
      if (value === 'token') {
        requests++
        if (!allow) throw new Error('unavailable')
        return 'sample-access'
      }
      events.push(JSON.parse(value))
      return true
    }
  }
  const sandbox = {
    window: {
      setTimeout(fn) { tick=fn;return 1 },
      clearTimeout() { tick=undefined },
      webkit: { messageHandlers: { studio } },
      addEventListener(k, f) { handlers[k] = f }
    },
    Spotify: { Player: class {
      constructor(o) { opts = o }
      addListener(k, f) { handlers[k] = f }
      getCurrentState(){return Promise.resolve(next)}
      disconnect() { closed = true }
      connect() { return Promise.resolve(connect) }
    }}
  }
  vm.runInNewContext(code, sandbox)
  assert.equal(opts, undefined)
  sandbox.window.onSpotifyWebPlaybackSDKReady()
  return { poll(value){next=value;return tick?.()}, events, opts, handlers, isClosed: () => closed, requests: () => requests }
}

test('only the SDK requests tokens, via a native message', async () => {
  assert.ok(html.includes('src="https://sdk.scdn.co/spotify-player.js"'))
  assert.doesNotMatch(code, /fetch\(|XMLHttpRequest|location\.|localStorage|sessionStorage/)
  const s = load()
  assert.equal(s.opts.name, 'Monify Studio')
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
test('SDK error details stay out of messages', () => {
  const s = load()
  const errors = ['initialization_error', 'authentication_error', 'account_error', 'autoplay_failed', 'playback_error']
  for (const kind of errors) s.handlers[kind]({ message: 'private detail' })
  assert.deepEqual(s.events, errors.map(type => ({ type })))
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
