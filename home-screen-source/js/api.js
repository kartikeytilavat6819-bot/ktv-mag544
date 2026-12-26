// Stalker/Ministra portal client. Sign-in sends the same fields as the portal's own page (v5.6.10),
// because the server checks device_id/signature against the box the subscription belongs to.
var api = (function () {
  var stb = window.gSTB;
  var BASE = KTV.portal + '/stalker_portal/server/load.php'; // js/config.js
  var PORTAL_VER = '5.6.10';
  var token = '', random = '', dev = {}, ua = [];

  function clearnl(s) { return String(s == null ? '' : s).replace(/(\r\n|\n|\r)/g, ''); }

  function query(params) {
    var a = [];
    params.JsHttpRequest = '1-xml';
    for (var k in params) {
      var v = params[k];
      a.push(k + '=' + (v === false ? 0 : v === true ? 1 : v));
    }
    return a.join('&');
  }

  // A token can expire while the box sits on; the server then answers plain "Authorization failed." -> sign in again.
  // Every sign-in cancels the token before it, so requests that fail together share one sign-in.
  var waiting = null;
  function load(params, cb, tries) {
    var copy = {}, used = token;
    for (var k in params) copy[k] = params[k];
    tries = tries || 0;
    send(params, function (r, status, text) {
      if (r || !/Authorization failed/.test(text || '') || params.type == 'stb') return cb(r, status);
      function again(ok) {
        if (!ok || tries >= 2) { api.fails++; return cb(null, status); }
        load(copy, cb, tries + 1);
      }
      if (waiting) return waiting.push(again);
      if (tries >= 2 || (token && token != used)) return again(true); // signed in again meanwhile: just ask with the new token
      waiting = [again];
      login(function (p) { var w = waiting; waiting = null; w.forEach(function (f) { f(p); }); });
    });
  }

  // No usable answer (network drop, server error, or nothing for 30 s) is asked again after 1 s and 2 s. Only then does cb get null,
  // and api.fails goes up, so a caller can tell "couldn't ask" from "there is none".
  function send(params, cb, tries) {
    var x = new XMLHttpRequest(), over = false;
    tries = tries || 0;
    function end(ok, r) {
      if (over) return;
      over = true; clearTimeout(limit);
      var status = x.readyState == 4 ? x.status : 0; // no answer at all: this browser throws when asked for its status
      if (!ok && tries < 2) return setTimeout(function () { send(params, cb, tries + 1); }, 1000 * (tries + 1));
      if (!ok) api.fails++;
      if (!ok || tries) api.note(params.action + (ok ? ' worked on try ' + (tries + 1) : ' failed, http ' + status));
      cb(r, status, ok ? x.responseText : '');
    }
    var limit = setTimeout(function () { end(false, null); x.abort(); }, 30000);
    x.open('GET', BASE + '?' + query(params), true);
    // The provider page sets these as cookies on its own origin; a file:// page must send them as a header.
    x.setRequestHeader('Cookie', 'mac=' + encodeURIComponent(dev.mac) + '; stb_lang=' + encodeURIComponent(dev.lang) +
      '; timezone=' + encodeURIComponent(dev.tz) + '; adid=' + encodeURIComponent(dev.adid));
    x.setRequestHeader('X-User-Agent', ua.join('; '));
    if (token) x.setRequestHeader('Authorization', 'Bearer ' + token);
    x.onreadystatechange = function () {
      if (x.readyState != 4) return;
      var r = null, ok = /Authorization failed/.test(x.responseText || '');
      try { r = JSON.parse(x.responseText).js; ok = true; } catch (e) {}
      end(ok, r);
    };
    x.send();
  }

  function readDevice() {
    var link = [];
    try { if (stb.GetLanLinkStatus()) link.push('Ethernet'); if (stb.GetWifiLinkStatus()) link.push('WiFi'); } catch (e) {}
    var ad = {};
    try { ad = JSON.parse(stb.LoadUserData('ad.json') || '{}') || {}; } catch (e) {}
    dev = {
      mac: clearnl(stb.GetDeviceMacAddress()).toUpperCase(),
      sn: clearnl(stb.GetDeviceSerialNumber()),
      type: clearnl(stb.GetDeviceModelExt()),
      lang: clearnl(stb.RDir('getenv language')),
      tz: clearnl(stb.RDir('getenv timezone_conf')),
      image_version: clearnl(stb.RDir('ImageVersion')),
      hw_version: stb.GetDeviceVersionHardware ? stb.GetDeviceVersionHardware() : '',
      num_banks: clearnl(stb.RDir('getenv mtdparts')).indexOf('RootFs2') > 0 ? 2 : 1,
      adid: ad.tracking_id || ''
    };
    dev.version = 'ImageDescription: ' + clearnl(stb.RDir('ImageDescription')) + '; ImageDate: ' +
      clearnl(stb.RDir('ImageDate')) + '; PORTAL version: ' + PORTAL_VER + '; API Version: ' + stb.Version();
    ua = ['Model: ' + dev.type];
    if (stb.GetWifiLinkStatus) ua.push('Link: ' + link.join(','));
  }

  // cb(profile or null, error message)
  function login(cb) {
    readDevice();
    token = '';
    var prehash = stb.GetHashVersion1 ? stb.GetHashVersion1(dev.type, dev.version.substr(0, 56)) : 0;
    load({ type: 'stb', action: 'handshake', token: '', prehash: prehash }, function (r) {
      if (!r || !r.token) return cb(null, 'handshake failed');
      token = r.token; random = r.random || '';
      var device_id = stb.GetUID ? stb.GetUID() : '';
      var device_id2 = stb.GetUID ? (stb.GetUID(token) == stb.GetUID(token, token) ? '' : stb.GetUID('device_id', token)) : '';
      var metrics = { mac: dev.mac, sn: dev.sn, model: dev.type, type: 'STB', uid: device_id2, random: random };
      var gstbCount = 0;
      for (var d in stb) if (stb.hasOwnProperty(d)) gstbCount++;
      load({
        type: 'stb', action: 'get_profile', hd: 1, ver: dev.version, num_banks: dev.num_banks, sn: dev.sn,
        stb_type: dev.type, client_type: 'STB', image_version: dev.image_version,
        video_out: stb.GetHDMIConnectionState ? (stb.GetHDMIConnectionState() == 0 && window.innerHeight <= 576 ? 'rca' : 'hdmi') : '',
        device_id: device_id, device_id2: device_id2, signature: stb.GetUID ? stb.GetUID(random) : '',
        auth_second_step: 0, hw_version: dev.hw_version, not_valid_token: r.not_valid ? 1 : 0,
        metrics: encodeURIComponent(JSON.stringify(metrics)),
        hw_version_2: stb.GetHashVersion1 ? stb.GetHashVersion1(JSON.stringify(metrics), random) : '',
        timestamp: Math.round(new Date().getTime() / 1000), api_signature: gstbCount, prehash: prehash
      }, function (p) {
        if (!p) return cb(null, 'no profile');
        if (p.status && p.status != 0) return cb(null, p.msg || p.block_msg || ('status ' + p.status));
        cb(p);
      });
    });
  }

  // Every page of a get_ordered_list (seasons, episodes, files are short; capped at 20 pages).
  function loadAll(params, cb) {
    var all = [];
    (function page(p) {
      params.p = p;
      load(params, function (r) {
        var d = (r && r.data) || [];
        all = all.concat(d);
        var total = r ? +r.total_items || 0 : 0;
        if (d.length && all.length < total && p < 20) page(p + 1); else cb(all);
      });
    })(1);
  }

  return {
    fails: 0,
    note: function () {}, // app.js points this at its log
    login: login,
    load: load,
    loadAll: loadAll,
    // cmd -> playable URL ("ffmpeg http://..." etc; gSTB.Play understands the solution prefix)
    link: function (type, cmd, series, cb) {
      // Normally there in 0.2 s, but now and then the answer never comes: then it is asked again after 2.5 s. Only the newest link works, so
      // the second answer counts, and the first one only if the second fails.
      var second = false, done = false, spare = null, left = 1;
      function ask(mine) {
        load({ type: type, action: 'create_link', cmd: encodeURIComponent(cmd), series: series || '', forced_storage: '',
          disable_ad: 0, download: 0, force_ch_link_check: 0 }, function (r) {
          left--;
          if (done) return;
          if (left && (!r || !r.cmd || mine != second)) { spare = r && r.cmd ? r : spare; return; }
          done = true; if (!r || !r.cmd) r = spare || r;
          cb(r && r.cmd, r ? r.error : 'no reply');
        });
      }
      ask(false);
      setTimeout(function () { if (!done && left) { second = true; left++; ask(true); } }, 2500);
    }
  };
})();
