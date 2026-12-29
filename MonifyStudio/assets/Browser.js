(() => {
  // Installed in the shared player's bridge slot before the SDK runs.
  const launch = location.hash.slice(1);
  history.replaceState(null, '', '/');
  document.body.style.cssText = 'margin:0;background:radial-gradient(ellipse at top,#302353,#0c0b14 80%);color:white;font:16px system-ui;display:grid;min-height:100vh;place-items:center;text-align:center';
  const panel = document.createElement('main');
  const title = document.createElement('h1');
  title.textContent = 'Monify';
  const status = document.createElement('p');
  status.role = 'status';
  status.style.color = '#d5cfe4';
  status.textContent = 'Oynatıcı bağlanıyor…';
  panel.append(title, status);
  document.body.append(panel);

  let key, heartbeat, pendingToken, ended = false;
  async function send(path, auth, body) {
    const r = await fetch('/' + path, {
      method:'POST', headers:{'X-Monify':auth}, body, credentials:'omit',
      mode:'same-origin', redirect:'error', cache:'no-store', referrerPolicy:'same-origin',
      keepalive:path === 'close', signal:AbortSignal.timeout(path === 'token' ? 15000 : 5000)
    });
    if (!r.ok) throw new Error('Bağlantı kesildi.');
    return r.text();
  }
  function stop(leaving = false) {
    if (ended) return;
    ended = true;
    clearTimeout(heartbeat);
    key = undefined;
    status.textContent = 'Bağlantı kapandı. Yeniden bağlanmak için Monify’da tarayıcıyı seç.';
    if (!leaving) {
      reset('blocked');
      player?.disconnect();
    }
  }
  async function ping() {
    try {
      const ms=await send('ping', key);
      if(!ended)window.monifyAudio?.transition(Number(ms));
      if (!ended) heartbeat = setTimeout(ping, 2000);
    } catch { stop(); }
  }
  window.addEventListener('pagehide', () => {
    if (key) send('close', key).catch(() => {});
    stop(true); // The shared player handles disconnection on pagehide.
  });
  window.addEventListener('DOMContentLoaded', async () => {
    if (!/^[\w-]{43}$/.test(launch)) return stop();
    try {
      const secret = await send('claim', launch);
      if (ended) return;
      key = secret;
      ping();
      const sdk = document.createElement('script');
      sdk.src = document.getElementById('sdk').dataset.src;
      sdk.onerror = () => emit('initialization_error');
      document.head.append(sdk);
    } catch { stop(); }
  }, {once:true});
  const messages = {
    ready:'Bağlandı. Bu sekmeyi açık tut ve Monify’dan bir parça seç.',
    state:'Müziği Monify’dan yönetebilirsin. Bu sekmeyi açık tut.',
    activation_cancelled:'Oynatma iptal edildi. Monify’dan tekrar deneyebilirsin.',
    authentication_error:'Spotify oturumunu Monify’da yenile.',
    account_error:'Spotify Premium hesabı gerekiyor.',
    initialization_error:'Oynatıcı başlatılamadı. Tarayıcının korumalı içerik ayarlarını kontrol et.',
    playback_error:'Parça başlatılamadı. Monify’dan tekrar deneyebilirsin.',
    stalled:'Ses başlamadı. Monify’dan tekrar deneyebilirsin.',
    closed:'Oynatıcı çevrimdışı.'
  };
  return { async postMessage(message) {
    if (!key || ended) throw new Error();
    if (message === 'token') {
      pendingToken ??= send('token', key).finally(() => { pendingToken = undefined; });
      const token = await pendingToken;
      if (ended) throw new Error();
      return token;
    }
    const {type} = JSON.parse(message);
    if (messages[type]) status.textContent = messages[type];
    await send('event', key, message);
  }};
})()
