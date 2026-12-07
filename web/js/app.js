/*!
 * ECU POCKET OS — web/js/app.js
 * (c) MECU Interactive. All rights reserved. v1.1.0.
 *
 * Builds the dashboard UI. Everything runs locally: no network requests, no
 * persistent browser storage. Pure logic lives in lib.js (global `ECU`).
 * All text is inserted with textContent, never innerHTML.
 */
(function () {
  'use strict';

  const ECU = window.ECU;
  if (!ECU) { throw new Error('lib.js must load before app.js'); }

  /* Official MECU INTERACTIVE eagle emblem (cream on transparent, 1091x584),
     copied from assets/branding/mecu-emblem.png. Local file only. */
  const CONFIG = {
    emblemSrc: 'assets/mecu-emblem.png',
    version: 'v1.1.0',
    stage: 'Stable',
    chunkBytes: 4 * 1024 * 1024
  };

  /* ---------------------------------------------------------------- */
  /* Tiny DOM helper                                                    */
  /* ---------------------------------------------------------------- */

  /** h('div', {class:'x', onclick:fn, 'aria-label':'y'}, child | [children] | 'text') */
  function h(tag, attrs, kids) {
    const el = document.createElement(tag);
    if (attrs) {
      for (const k in attrs) {
        const v = attrs[k];
        if (v === null || v === undefined || v === false) continue;
        if (k === 'class') el.className = v;
        else if (k === 'text') el.textContent = v;
        else if (k.slice(0, 2) === 'on' && typeof v === 'function') el.addEventListener(k.slice(2), v);
        else el.setAttribute(k, v === true ? '' : v);
      }
    }
    append(el, kids);
    return el;
  }

  function append(el, kids) {
    if (kids === null || kids === undefined || kids === false) return;
    if (Array.isArray(kids)) { kids.forEach(function (c) { append(el, c); }); return; }
    el.appendChild(typeof kids === 'object' ? kids : document.createTextNode(String(kids)));
  }

  function clear(el) { while (el.firstChild) el.removeChild(el.firstChild); }

  let uid = 0;
  function nextId(prefix) { uid += 1; return prefix + '-' + uid; }

  function field(labelText, control, id) {
    return h('div', { class: 'field' }, [
      h('label', { class: 'label', for: id, text: labelText }),
      control
    ]);
  }

  function selectWrap(select) { return h('div', { class: 'select-wrap' }, select); }

  /** Copy text to the clipboard. Resolves true/false. Works on file:// via a fallback. */
  function copyText(text) {
    if (navigator.clipboard && window.isSecureContext) {
      return navigator.clipboard.writeText(text).then(function () { return true; }, function () { return legacyCopy(text); });
    }
    return Promise.resolve(legacyCopy(text));
  }

  function legacyCopy(text) {
    const ta = h('textarea', { 'aria-hidden': 'true', tabindex: '-1', readonly: '' });
    ta.value = text;
    ta.style.position = 'fixed';
    ta.style.top = '-1000px';
    document.body.appendChild(ta);
    ta.select();
    let ok = false;
    try { ok = document.execCommand('copy'); } catch (e) { ok = false; }
    document.body.removeChild(ta);
    return ok;
  }

  /** A button that copies `getText()` and briefly says COPIED / FAILED. */
  function copyButton(getText, label) {
    const base = label || 'Copy';
    let timer = 0;
    const btn = h('button', { type: 'button', class: 'btn', text: base });
    btn.addEventListener('click', function () {
      const text = getText();
      if (!text) return;
      Promise.resolve(copyText(text)).then(function (ok) {
        btn.textContent = ok ? 'Copied' : 'Copy failed';
        clearTimeout(timer);
        timer = setTimeout(function () { btn.textContent = base; }, 1600);
      });
    });
    return btn;
  }

  /* ---------------------------------------------------------------- */
  /* Header                                                             */
  /* ---------------------------------------------------------------- */

  const THEMES = [
    { id: 'phosphor', label: 'Phosphor' },
    { id: 'mono', label: 'Mono' },
    { id: 'neutral', label: 'Neutral' }
  ];

  function setTheme(id) {
    document.documentElement.setAttribute('data-theme', id);
    document.querySelectorAll('.themes button').forEach(function (b) {
      b.setAttribute('aria-pressed', String(b.dataset.theme === id));
    });
  }

  function buildHeader() {
    const current = document.documentElement.getAttribute('data-theme') || 'phosphor';
    const buttons = THEMES.map(function (t) {
      const b = h('button', { type: 'button', 'data-theme': t.id, 'aria-pressed': String(t.id === current), text: t.label });
      b.addEventListener('click', function () { setTheme(t.id); });
      return b;
    });
    return h('header', { class: 'masthead' }, [
      h('div', { class: 'brand' }, [
        h('img', { class: 'brand-mark', src: CONFIG.emblemSrc, alt: 'MECU Interactive eagle emblem', width: '1091', height: '584' }),
        h('div', { class: 'brand-text' }, [
          h('h1', { class: 'brand-lead', text: 'MECU INTERACTIVE' }),
          h('p', { class: 'brand-sub', text: 'ECU \u00b7 POCKET OS' }),
          h('p', { class: 'brand-tag', text: 'Your digital toolkit. Everywhere.' })
        ])
      ]),
      h('div', { class: 'masthead-side' }, [
        h('span', { class: 'version' }, [h('b', { text: CONFIG.version }), ' ' + CONFIG.stage]),
        h('div', { class: 'themes', role: 'group', 'aria-label': 'Colour theme' }, buttons)
      ])
    ]);
  }

  /* ---------------------------------------------------------------- */
  /* Overview                                                           */
  /* ---------------------------------------------------------------- */

  function na() { return h('span', { class: 'na', text: 'not exposed' }); }

  function has(v) { return v !== undefined && v !== null && v !== '' && !(typeof v === 'number' && !isFinite(v)); }

  function safe(fn) { try { return fn(); } catch (e) { return undefined; } }

  function detectPlatform() {
    const uad = navigator.userAgentData;
    if (uad && has(uad.platform)) return { value: uad.platform, note: 'navigator.userAgentData.platform' };
    if (has(navigator.platform)) return { value: navigator.platform, note: 'navigator.platform (legacy, may be generic)' };
    return null;
  }

  function mq(q) { return safe(function () { return window.matchMedia(q).matches; }); }

  function overviewFields() {
    const f = [];
    const plat = detectPlatform();

    f.push({ label: 'Logical cores', get: function () { return has(navigator.hardwareConcurrency) ? String(navigator.hardwareConcurrency) : null; }, note: 'navigator.hardwareConcurrency; browsers may cap it' });
    f.push({ label: 'Device memory', get: function () { return has(navigator.deviceMemory) ? '\u2248 ' + navigator.deviceMemory + ' GB' : null; }, note: 'navigator.deviceMemory; rounded, Chromium only' });
    f.push({ label: 'Platform', get: function () { return plat ? plat.value : null; }, note: plat ? plat.note : 'navigator.platform' });
    f.push({ label: 'Browser', get: function () {
      const uad = navigator.userAgentData;
      if (!uad || !uad.brands) return null;
      const brands = uad.brands.filter(function (b) { return !/not.?a.?brand/i.test(b.brand); });
      return brands.length ? brands.map(function (b) { return b.brand + ' ' + b.version; }).join(', ') : null;
    }, note: 'navigator.userAgentData.brands; not in Firefox or Safari' });
    f.push({ label: 'Language', get: function () { return has(navigator.language) ? navigator.language : null; }, note: 'navigator.language' });
    f.push({ label: 'Preferred languages', get: function () { return navigator.languages && navigator.languages.length ? navigator.languages.join(', ') : null; }, note: 'navigator.languages' });
    f.push({ label: 'Time zone', get: function () { return safe(function () { return Intl.DateTimeFormat().resolvedOptions().timeZone; }) || null; }, note: 'Intl.DateTimeFormat' });
    f.push({ label: 'Screen size', get: function () { return has(screen.width) ? screen.width + ' \u00d7 ' + screen.height + ' px' : null; }, note: 'screen.width \u00d7 screen.height (CSS pixels)' });
    f.push({ label: 'Usable screen area', get: function () { return has(screen.availWidth) ? screen.availWidth + ' \u00d7 ' + screen.availHeight + ' px' : null; }, note: 'screen.availWidth \u00d7 availHeight' });
    f.push({ label: 'Window (viewport)', live: true, get: function () { return window.innerWidth + ' \u00d7 ' + window.innerHeight + ' px'; }, note: 'window.innerWidth \u00d7 innerHeight; updates on resize' });
    f.push({ label: 'Pixel ratio', get: function () { return has(window.devicePixelRatio) ? String(Math.round(window.devicePixelRatio * 100) / 100) : null; }, note: 'window.devicePixelRatio' });
    f.push({ label: 'Colour depth', get: function () { return has(screen.colorDepth) ? screen.colorDepth + '-bit' : null; }, note: 'screen.colorDepth' });
    f.push({ label: 'Orientation', get: function () { return safe(function () { return screen.orientation.type; }) || null; }, note: 'screen.orientation.type' });
    f.push({ label: 'Touch points', get: function () { return has(navigator.maxTouchPoints) ? String(navigator.maxTouchPoints) : null; }, note: 'navigator.maxTouchPoints' });
    f.push({ label: 'Colour scheme preference', get: function () {
      const dark = mq('(prefers-color-scheme: dark)'); const light = mq('(prefers-color-scheme: light)');
      if (dark === undefined) return null;
      return dark ? 'dark' : light ? 'light' : 'no preference';
    }, note: 'prefers-color-scheme media query' });
    f.push({ label: 'Reduced motion', get: function () { const r = mq('(prefers-reduced-motion: reduce)'); return r === undefined ? null : r ? 'requested' : 'not requested'; }, note: 'prefers-reduced-motion media query' });
    f.push({ label: 'Connectivity flag', live: true, get: function () { return has(navigator.onLine) ? (navigator.onLine ? 'browser says online' : 'browser says offline') : null; }, note: 'navigator.onLine; a flag only, this page never uses the network' });
    f.push({ label: 'User agent', wide: true, small: true, get: function () { return has(navigator.userAgent) ? navigator.userAgent : null; }, note: 'navigator.userAgent' });
    return f;
  }

  function statCard(def) {
    const valueEl = h('div', { class: 'value' + (def.small ? ' small' : '') });
    function render() {
      clear(valueEl);
      const v = safe(def.get);
      if (has(v)) valueEl.textContent = v; else valueEl.appendChild(na());
    }
    render();
    const card = h('div', { class: 'stat' + (def.wide ? ' wide' : '') }, [
      h('span', { class: 'label', text: def.label }),
      valueEl,
      def.note ? h('div', { class: 'note', text: def.note }) : null,
      h('span', { class: 'tag', text: 'browser-reported' })
    ]);
    return { el: card, refresh: render, live: !!def.live };
  }

  /** Chromium-only JS heap numbers, shown with a hairline gauge when exposed. */
  function heapCard() {
    const valueEl = h('div', { class: 'value' });
    const fill = h('i');
    const gauge = h('div', { class: 'gauge', role: 'presentation' }, fill);
    function render() {
      clear(valueEl);
      const m = safe(function () { return performance.memory; });
      if (m && has(m.usedJSHeapSize) && has(m.jsHeapSizeLimit) && m.jsHeapSizeLimit > 0) {
        valueEl.textContent = ECU.formatBytes(m.usedJSHeapSize) + ' of ' + ECU.formatBytes(m.jsHeapSizeLimit);
        fill.style.width = Math.min(100, (m.usedJSHeapSize / m.jsHeapSizeLimit) * 100).toFixed(2) + '%';
        gauge.hidden = false;
      } else {
        valueEl.appendChild(na());
        gauge.hidden = true;
      }
    }
    render();
    return {
      el: h('div', { class: 'stat' }, [
        h('span', { class: 'label', text: 'JS heap in use (this page)' }),
        valueEl, gauge,
        h('div', { class: 'note', text: 'performance.memory; Chromium only, coarse' }),
        h('span', { class: 'tag', text: 'browser-reported' })
      ]),
      refresh: render,
      live: true
    };
  }

  /** Self-check: what did this page load, and from where? Uses the Resource Timing list. */
  function offlineCard() {
    const valueEl = h('div', { class: 'value' });
    const noteEl = h('div', { class: 'note' });
    function render() {
      clear(valueEl); clear(noteEl);
      const proto = location.protocol;
      const entries = safe(function () { return performance.getEntriesByType('resource'); });
      // Some browsers list nothing for file:// pages; an empty list is "unknown", not "zero".
      if (!entries || !entries.length) {
        valueEl.appendChild(na());
        noteEl.textContent = 'Resource Timing lists no entries for this page. The page policy still blocks any non-local request.';
        return;
      }
      const base = location.href.replace(/[^/]*([?#].*)?$/, '');
      const external = entries.filter(function (e) { return e.name.indexOf(base) !== 0 && e.name.indexOf('data:') !== 0 && e.name.indexOf('blob:') !== 0; });
      valueEl.textContent = entries.length + ' local, ' + external.length + ' external';
      noteEl.textContent = 'Resource Timing for ' + proto + '// page loads. Policy: default-src \'self\'.';
    }
    render();
    return {
      el: h('div', { class: 'stat' }, [
        h('span', { class: 'label', text: 'Resources this page loaded' }),
        valueEl, noteEl,
        h('span', { class: 'tag', text: 'browser-reported' })
      ]),
      refresh: render, live: false
    };
  }

  function buildOverview() {
    const cards = overviewFields().map(statCard);
    cards.push(heapCard());
    cards.push(offlineCard());
    const grid = h('div', { class: 'grid' }, cards.map(function (c) { return c.el; }));

    let queued = false;
    function refreshLive() {
      if (queued) return;
      queued = true;
      requestAnimationFrame(function () { queued = false; cards.forEach(function (c) { if (c.live) c.refresh(); }); });
    }
    window.addEventListener('load', function () { cards.forEach(function (c) { c.refresh(); }); });
    window.addEventListener('resize', refreshLive);
    window.addEventListener('online', refreshLive);
    window.addEventListener('offline', refreshLive);
    setInterval(function () { if (!document.hidden) refreshLive(); }, 2000);

    return h('div', null, [
      h('div', { class: 'panel-head' }, [
        h('h2', { text: 'Overview' }),
        h('p', { text: 'What this browser reports about the device it runs on. Nothing here is measured by the page itself, and a browser may round, cap or hide any value. Where a value is missing it says so.' })
      ]),
      grid
    ]);
  }

  /* ---------------------------------------------------------------- */
  /* Checksum                                                           */
  /* ---------------------------------------------------------------- */

  function buildChecksum() {
    const fileId = nextId('file');
    const verifyId = nextId('verify');
    let run = 0; // increments to cancel an in-flight hash
    let digest = '';

    const fileInput = h('input', { type: 'file', id: fileId, class: 'visually-hidden' });
    const drop = h('label', { class: 'drop', for: fileId }, [
      h('strong', { text: 'Choose a file to hash' }),
      h('span', { class: 'hint', text: 'or drop one here. It is read in chunks on this device and never uploaded.' }),
      h('span', { class: 'btn', text: 'Browse' })
    ]);

    const nameEl = h('div', { class: 'value', text: '\u2014' });
    const sizeEl = h('div', { class: 'value mono', text: '\u2014' });
    const timeEl = h('div', { class: 'value mono', text: '\u2014' });

    const barFill = h('i');
    const bar = h('div', { class: 'bar', role: 'progressbar', 'aria-label': 'Hashing progress', 'aria-valuemin': '0', 'aria-valuemax': '100', 'aria-valuenow': '0' }, barFill);
    const pctEl = h('span', { text: '0%' });
    const detailEl = h('span', { text: 'idle' });
    const statusEl = h('p', { class: 'hint', role: 'status', 'aria-live': 'polite', text: 'No file selected.' });
    const cancelBtn = h('button', { type: 'button', class: 'btn', text: 'Cancel', disabled: true });

    const digestEl = h('div', { class: 'digest empty', 'data-testid': 'digest', text: 'SHA-256 digest will appear here' });
    const copyBtn = copyButton(function () { return digest; }, 'Copy digest');
    copyBtn.disabled = true;

    const verifyInput = h('input', { type: 'text', id: verifyId, autocomplete: 'off', spellcheck: 'false', placeholder: 'Paste the expected SHA-256 here', 'aria-describedby': verifyId + '-hint' });
    const verdict = h('span', { class: 'verdict', role: 'status', 'aria-live': 'polite' }, [h('span', { class: 'glyph', 'aria-hidden': 'true', text: '\u2022' }), h('span', { text: 'Waiting for digest' })]);

    function setVerdict(kind, glyph, text) {
      verdict.className = 'verdict' + (kind ? ' ' + kind : '');
      verdict.firstChild.textContent = glyph;
      verdict.lastChild.textContent = text;
    }

    function updateVerdict() {
      const pasted = verifyInput.value;
      if (!digest) {
        setVerdict('', '\u2022', pasted.trim() ? 'Pasted \u2014 waiting for digest' : 'Waiting for digest');
        return;
      }
      const r = ECU.digest.compare(digest, pasted);
      if (r === 'match') setVerdict('match', '\u2713', 'Match');
      else if (r === 'mismatch') setVerdict('mismatch', '\u2717', 'Mismatch');
      else if (r === 'invalid') setVerdict('invalid', '!', 'Not a SHA-256 digest');
      else setVerdict('', '\u2022', 'Paste a digest to verify');
    }

    function setProgress(done, total) {
      const pct = total > 0 ? Math.min(100, (done / total) * 100) : 100;
      barFill.style.width = pct.toFixed(1) + '%';
      bar.setAttribute('aria-valuenow', String(Math.round(pct)));
      pctEl.textContent = (pct >= 99.95 ? '100' : pct.toFixed(1)) + '%';
      detailEl.textContent = ECU.formatBytes(done) + ' / ' + ECU.formatBytes(total);
    }

    function setDigest(hex) {
      digest = hex;
      digestEl.textContent = hex || 'SHA-256 digest will appear here';
      digestEl.className = 'digest' + (hex ? '' : ' empty');
      copyBtn.disabled = !hex;
      updateVerdict();
    }

    /** Read one slice. Uses Blob.arrayBuffer when present, FileReader otherwise. */
    function readSlice(blob) {
      if (blob.arrayBuffer) return blob.arrayBuffer();
      return new Promise(function (resolve, reject) {
        const fr = new FileReader();
        fr.onload = function () { resolve(fr.result); };
        fr.onerror = function () { reject(fr.error || new Error('read failed')); };
        fr.readAsArrayBuffer(blob);
      });
    }

    async function hashFile(file) {
      const mine = ++run;
      setDigest('');
      nameEl.textContent = file.name;
      sizeEl.textContent = ECU.formatBytes(file.size) + ' (' + file.size.toLocaleString('en-US') + ' bytes)';
      timeEl.textContent = '\u2026';
      setProgress(0, file.size);
      statusEl.textContent = 'Hashing\u2026';
      cancelBtn.disabled = false;
      const hasher = ECU.sha256.init();
      const t0 = performance.now();
      try {
        let off = 0;
        while (off < file.size) {
          const end = Math.min(off + CONFIG.chunkBytes, file.size);
          const buf = await readSlice(file.slice(off, end));
          if (mine !== run) return; // cancelled or replaced by a newer file
          hasher.update(new Uint8Array(buf));
          off = end;
          setProgress(off, file.size);
        }
        const hex = hasher.digestHex();
        if (mine !== run) return;
        const secs = (performance.now() - t0) / 1000;
        timeEl.textContent = secs.toFixed(secs < 10 ? 2 : 1) + ' s' + (file.size && secs > 0 ? ' \u00b7 ' + ECU.formatBytes(file.size / secs) + '/s' : '');
        setProgress(file.size, file.size);
        setDigest(hex);
        statusEl.textContent = 'Done. SHA-256 of ' + file.name + ' computed locally.';
      } catch (err) {
        if (mine !== run) return;
        timeEl.textContent = '\u2014';
        statusEl.textContent = 'Could not read the file: ' + (err && err.message ? err.message : 'unknown error') + '. It may have been moved or changed while reading.';
      } finally {
        if (mine === run) cancelBtn.disabled = true;
      }
    }

    cancelBtn.addEventListener('click', function () {
      run++;
      cancelBtn.disabled = true;
      detailEl.textContent = 'cancelled';
      timeEl.textContent = '\u2014';
      statusEl.textContent = 'Cancelled.';
      setDigest('');
    });

    fileInput.addEventListener('change', function () {
      const f = fileInput.files && fileInput.files[0];
      if (f) hashFile(f);
    });

    ['dragenter', 'dragover'].forEach(function (ev) {
      drop.addEventListener(ev, function (e) { e.preventDefault(); drop.classList.add('over'); });
    });
    ['dragleave', 'drop'].forEach(function (ev) {
      drop.addEventListener(ev, function (e) { e.preventDefault(); drop.classList.remove('over'); });
    });
    drop.addEventListener('drop', function (e) {
      const f = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
      if (f) hashFile(f);
    });
    // A file dropped outside the zone would navigate away from the dashboard; stop that.
    window.addEventListener('dragover', function (e) { e.preventDefault(); });
    window.addEventListener('drop', function (e) { e.preventDefault(); });

    verifyInput.addEventListener('input', updateVerdict);

    const root = h('div', null, [
      h('div', { class: 'panel-head' }, [
        h('h2', { text: 'Checksum' }),
        h('p', { text: 'SHA-256 of any file, computed in your browser by streaming it in 4 MiB chunks. Handy for checking a download or confirming a copy on this drive is intact.' })
      ]),
      h('div', { class: 'card' }, [
        fileInput, drop,
        h('div', { class: 'progress' }, [
          bar,
          h('div', { class: 'meta' }, [pctEl, detailEl])
        ]),
        h('div', { class: 'row' }, [statusEl, cancelBtn])
      ]),
      h('div', { class: 'card' }, [
        h('div', { class: 'fileinfo' }, [
          h('div', null, [h('span', { class: 'label', text: 'File' }), nameEl]),
          h('div', null, [h('span', { class: 'label', text: 'Size' }), sizeEl]),
          h('div', null, [h('span', { class: 'label', text: 'Time' }), timeEl])
        ])
      ]),
      h('div', { class: 'card stack' }, [
        h('div', null, [h('span', { class: 'label card-title', text: 'SHA-256' }), digestEl]),
        h('div', { class: 'row' }, [copyBtn])
      ]),
      h('div', { class: 'card stack' }, [
        field('Paste to verify', verifyInput, verifyId),
        h('p', { class: 'hint', id: verifyId + '-hint', text: 'Accepts a bare hash, "sha256:\u2026", a sha256sum line, or Get-FileHash output. Case is ignored.' }),
        verdict
      ])
    ]);
    return root;
  }

  /* ---------------------------------------------------------------- */
  /* JSON tool                                                          */
  /* ---------------------------------------------------------------- */

  function buildJson() {
    const inId = nextId('json-in');
    const outId = nextId('json-out');
    let indent = '2';

    const input = h('textarea', { id: inId, spellcheck: 'false', autocomplete: 'off', autocapitalize: 'off', placeholder: '{"paste": "your JSON here"}', 'aria-describedby': 'json-status' });
    const output = h('textarea', { id: outId, readonly: '', spellcheck: 'false', placeholder: 'Result appears here' });
    const statusEl = h('div', { class: 'status', id: 'json-status', role: 'status', 'aria-live': 'polite' });
    const ctxEl = h('pre', { class: 'errctx', hidden: '' });
    const jumpBtn = h('button', { type: 'button', class: 'linkbtn', hidden: '', text: 'Go to error' });
    const sizeEl = h('p', { class: 'hint' });
    let lastError = null;

    function bytes(s) { return new Blob([s]).size; }

    function showOk(msg) {
      lastError = null;
      statusEl.className = 'status ok';
      statusEl.textContent = '\u2713 ' + msg;
      ctxEl.hidden = true; jumpBtn.hidden = true;
    }

    function showError(err, text) {
      lastError = err;
      statusEl.className = 'status err';
      clear(statusEl);
      statusEl.appendChild(document.createTextNode('\u2717 Line ' + err.line + ', column ' + err.column + ': ' + err.message));
      const ctx = ECU.json.errorContext(text, err);
      ctxEl.textContent = ctx.text + '\n' + ' '.repeat(ctx.caret) + '^';
      ctxEl.hidden = false; jumpBtn.hidden = false;
    }

    function reportSizes(before, after) {
      sizeEl.textContent = after === null ? '' : 'Input ' + before.toLocaleString('en-US') + ' bytes \u2192 output ' + after.toLocaleString('en-US') + ' bytes';
    }

    function validateOnly() {
      const text = input.value;
      if (!text.trim()) { lastError = null; statusEl.className = 'status'; statusEl.textContent = 'Paste JSON, then validate, format or minify.'; ctxEl.hidden = true; jumpBtn.hidden = true; return; }
      const r = ECU.json.validate(text);
      if (r.ok) showOk('Valid JSON'); else showError(r.error, text);
    }

    function act(kind) {
      const text = input.value;
      const r = kind === 'minify' ? ECU.json.minify(text) : ECU.json.format(text, indent);
      if (!r.ok) { output.value = ''; reportSizes(0, null); showError(r.error, text); return; }
      output.value = r.text;
      showOk(kind === 'minify' ? 'Valid JSON, minified' : 'Valid JSON, formatted');
      reportSizes(bytes(text), bytes(r.text));
    }

    let timer = 0;
    input.addEventListener('input', function () { clearTimeout(timer); timer = setTimeout(validateOnly, 200); });

    jumpBtn.addEventListener('click', function () {
      if (!lastError) return;
      input.focus();
      input.setSelectionRange(lastError.position, Math.min(input.value.length, lastError.position + 1));
    });

    const indentBtns = [['2', '2 spaces'], ['4', '4 spaces'], ['tab', 'Tab']].map(function (o) {
      const b = h('button', { type: 'button', 'aria-pressed': String(o[0] === indent), text: o[1] });
      b.addEventListener('click', function () {
        indent = o[0];
        indentBtns.forEach(function (x) { x.setAttribute('aria-pressed', String(x === b)); });
      });
      return b;
    });

    return h('div', null, [
      h('div', { class: 'panel-head' }, [
        h('h2', { text: 'JSON tool' }),
        h('p', { text: 'Validate, format or minify. Errors name the exact line and column. Number literals, escapes and key order are kept exactly as written.' })
      ]),
      h('div', { class: 'card stack' }, [
        h('div', { class: 'row' }, [
          h('button', { type: 'button', class: 'btn primary', text: 'Format', onclick: function () { act('format'); } }),
          h('button', { type: 'button', class: 'btn', text: 'Minify', onclick: function () { act('minify'); } }),
          h('button', { type: 'button', class: 'btn', text: 'Validate', onclick: validateOnly }),
          h('div', { class: 'seg', role: 'group', 'aria-label': 'Indent for Format' }, indentBtns),
          h('button', { type: 'button', class: 'btn', text: 'Clear', onclick: function () { input.value = ''; output.value = ''; reportSizes(0, null); validateOnly(); input.focus(); } })
        ]),
        h('div', null, [statusEl, ctxEl, jumpBtn]),
        h('div', { class: 'twocol' }, [
          field('Input', input, inId),
          field('Output', output, outId)
        ]),
        h('div', { class: 'row' }, [
          copyButton(function () { return output.value; }, 'Copy output'),
          h('button', { type: 'button', class: 'btn', text: 'Use output as input', onclick: function () { if (output.value) { input.value = output.value; validateOnly(); } } }),
          sizeEl
        ])
      ])
    ]);
  }

  /* ---------------------------------------------------------------- */
  /* Unit converter                                                     */
  /* ---------------------------------------------------------------- */

  function buildConverter() {
    const catId = nextId('cat'), valId = nextId('val'), fromId = nextId('from'), toId = nextId('to');
    const catSel = h('select', { id: catId });
    Object.keys(ECU.units.categories).forEach(function (k) {
      catSel.appendChild(h('option', { value: k, text: ECU.units.categories[k].label }));
    });
    const valInput = h('input', { type: 'text', id: valId, inputmode: 'decimal', autocomplete: 'off', value: '1', spellcheck: 'false' });
    const fromSel = h('select', { id: fromId });
    const toSel = h('select', { id: toId });
    const out = h('output', { class: 'result', for: valId + ' ' + fromId + ' ' + toId });
    const warn = h('p', { class: 'warn', hidden: '' });
    const tableHost = h('div', { class: 'card' });

    function fillUnits(sel, cat, selected) {
      clear(sel);
      let group = null; let groupName = null;
      cat.units.forEach(function (u) {
        if (u.group && u.group !== groupName) {
          groupName = u.group;
          group = h('optgroup', { label: groupName });
          sel.appendChild(group);
        }
        const opt = h('option', { value: u.id, text: u.label });
        (u.group ? group : sel).appendChild(opt);
      });
      sel.value = selected;
    }

    function loadCategory() {
      const cat = ECU.units.categories[catSel.value];
      fillUnits(fromSel, cat, cat.defaults[0]);
      fillUnits(toSel, cat, cat.defaults[1]);
      recalc();
    }

    function unitLabel(cat, id) {
      return cat.units.filter(function (u) { return u.id === id; })[0].label;
    }

    function recalc() {
      const key = catSel.value;
      const cat = ECU.units.categories[key];
      const n = ECU.units.parseNumber(valInput.value);
      clear(out); clear(tableHost); warn.hidden = true;
      valInput.setAttribute('aria-invalid', Number.isNaN(n) ? 'true' : 'false');
      if (Number.isNaN(n)) {
        out.textContent = valInput.value.trim() ? 'Enter a number, e.g. 12.5 or 1e6' : '\u2014';
        return;
      }
      const r = ECU.units.convert(key, fromSel.value, toSel.value, n);
      out.appendChild(document.createTextNode(ECU.units.format(r)));
      out.appendChild(document.createTextNode(' '));
      out.appendChild(h('small', { text: unitLabel(cat, toSel.value) }));
      if (key === 'temperature' && ECU.units.belowAbsoluteZero(fromSel.value, n)) {
        warn.textContent = 'That is below absolute zero, so it is not a physical temperature.';
        warn.hidden = false;
      }
      const rows = [h('caption', { class: 'label', text: ECU.units.format(n) + ' ' + unitLabel(cat, fromSel.value) + ' in every unit' })];
      let lastGroup = null;
      ECU.units.convertAll(key, fromSel.value, n).forEach(function (row, i) {
        const u = cat.units[i];
        if (u.group && u.group !== lastGroup) {
          lastGroup = u.group;
          rows.push(h('tr', { class: 'group' }, h('th', { colspan: '2', scope: 'colgroup', text: lastGroup })));
        }
        rows.push(h('tr', null, [h('th', { scope: 'row', text: row.label }), h('td', { text: ECU.units.format(row.value) })]));
      });
      tableHost.appendChild(h('table', { class: 'all' }, rows));
    }

    catSel.addEventListener('change', loadCategory);
    valInput.addEventListener('input', recalc);
    fromSel.addEventListener('change', recalc);
    toSel.addEventListener('change', recalc);

    const swap = h('button', { type: 'button', class: 'btn', text: 'Swap', 'aria-label': 'Swap from and to units', onclick: function () {
      const a = fromSel.value; fromSel.value = toSel.value; toSel.value = a; recalc();
    } });

    loadCategory();

    return h('div', null, [
      h('div', { class: 'panel-head' }, [
        h('h2', { text: 'Unit converter' }),
        h('p', { text: 'Data sizes in both SI (kB = 1000 B) and IEC (KiB = 1024 B), plus length, temperature and time.' })
      ]),
      h('div', { class: 'card stack' }, [
        h('div', { class: 'twocol' }, [
          field('Category', selectWrap(catSel), catId),
          field('Value', valInput, valId)
        ]),
        h('div', { class: 'conv' }, [
          field('From', selectWrap(fromSel), fromId),
          h('div', { class: 'swapcell' }, swap),
          field('To', selectWrap(toSel), toId)
        ]),
        out, warn
      ]),
      tableHost
    ]);
  }

  /* ---------------------------------------------------------------- */
  /* Quick reference                                                    */
  /* ---------------------------------------------------------------- */

  // Original, concise notes. [command, what it does, optional 'caution' flag].
  const REF = {
    windows: {
      label: 'Windows',
      groups: [
        { title: 'Files and folders', items: [
          ['dir  |  Get-ChildItem -Force', 'List the current folder, hidden items included (PowerShell form).'],
          ['cd <path>  |  Set-Location <path>', 'Change folder. Use cd /d D:\\ in cmd to switch drive too.'],
          ['mkdir <name>', 'Create a folder (parents are made as needed in PowerShell).'],
          ['Copy-Item <src> <dst> -Recurse', 'Copy a file or a whole folder tree.'],
          ['Move-Item <src> <dst>', 'Move or rename.'],
          ['Remove-Item <path> -Recurse', 'Delete without using the Recycle Bin.', 'caution'],
          ['robocopy <src> <dst> /MIR', 'Mirror a folder. Files only in <dst> are deleted.', 'caution'],
          ['tree <path> /f', 'Draw a folder tree including files (cmd).'],
          ['Get-FileHash <file> -Algorithm SHA256', 'Checksum a file; compare with the Checksum panel.'],
          ['attrib +h <file>', 'Hide a file (-h to unhide).']
        ] },
        { title: 'Text and search', items: [
          ['Get-Content <file> -Tail 50 -Wait', 'Show the last lines and keep following (like tail -f).'],
          ['Select-String -Path *.log -Pattern "error"', 'Search files for a pattern.'],
          ['<cmd> | clip', 'Put command output on the clipboard.'],
          ['Get-ChildItem -Recurse -Filter *.txt', 'Find files by name pattern.'],
          ['Measure-Object -Line -Word', 'Count lines and words piped in.']
        ] },
        { title: 'Processes and system', items: [
          ['systeminfo', 'OS version, uptime, memory and hotfix summary.'],
          ['Get-Process | Sort CPU -Desc | Select -First 10', 'Ten busiest processes by CPU time.'],
          ['Stop-Process -Name <name>  |  taskkill /IM <exe> /F', 'End a process by name.', 'caution'],
          ['Get-Service  |  Restart-Service <name>', 'Inspect or restart a service (admin for most).'],
          ['Get-Volume', 'Drives with size and free space.'],
          ['sfc /scannow', 'Verify and repair protected system files (admin).'],
          ['chkdsk C: /scan', 'Online check of a volume for errors.'],
          ['shutdown /r /t 0', 'Restart now. Use /s to shut down, /a to abort a countdown.', 'caution'],
          ['winver', 'Show the Windows version dialog.']
        ] },
        { title: 'Network', items: [
          ['ipconfig /all', 'Adapters, addresses, DNS servers, DHCP lease.'],
          ['ipconfig /flushdns', 'Clear the local DNS resolver cache.'],
          ['ping <host>  |  tracert <host>', 'Reachability and the hop-by-hop path.'],
          ['Test-NetConnection <host> -Port 443', 'Check that one TCP port is reachable.'],
          ['nslookup <name>', 'Ask DNS what a name resolves to.'],
          ['netstat -ano', 'Connections and listening ports with owning PIDs.'],
          ['netsh wlan show profiles', 'Wi-Fi networks this PC remembers.']
        ] },
        { title: 'Tools and help', items: [
          ['winget search <name>  |  winget upgrade --all', 'Find, install and update apps.'],
          ['Get-Help <cmdlet> -Examples', 'Built-in examples for a cmdlet.'],
          ['Get-Command *zip*', 'Discover commands by partial name.'],
          ['where.exe <name>', 'Where on PATH an executable lives.'],
          ['$env:PATH -split ";"', 'PATH, one folder per line.'],
          ['whoami /groups', 'Your account and its group memberships.']
        ] }
      ]
    },
    linux: {
      label: 'Linux',
      groups: [
        { title: 'Files and folders', items: [
          ['ls -lah', 'Long listing, hidden files, human-readable sizes.'],
          ['cd -', 'Jump back to the previous folder.'],
          ['mkdir -p a/b/c', 'Create nested folders in one go.'],
          ['cp -a <src> <dst>', 'Copy a tree, keeping permissions and timestamps.'],
          ['mv <src> <dst>', 'Move or rename.'],
          ['rm -r <path>', 'Delete a folder tree. There is no trash.', 'caution'],
          ['ln -s <target> <link>', 'Create a symbolic link.'],
          ['find . -name "*.log" -mtime -1', 'Find files by name and age (modified within a day).'],
          ['du -sh * | sort -h', 'Size of each item here, smallest to largest.'],
          ['tar -czf out.tgz <dir>  |  tar -xzf out.tgz', 'Create or unpack a gzip tarball.'],
          ['sha256sum <file>', 'Checksum a file.']
        ] },
        { title: 'Text and search', items: [
          ['grep -rn "text" .', 'Search recursively, with line numbers.'],
          ['tail -f <file>', 'Follow a growing file.'],
          ['less <file>', 'Page through a file (q quits, / searches).'],
          ['wc -l <file>', 'Count lines.'],
          ['sort | uniq -c | sort -nr', 'Frequency count of repeated lines.'],
          ['<cmd> 2>&1 | tee out.txt', 'Show output and save it, errors included.']
        ] },
        { title: 'Permissions', items: [
          ['chmod 640 <file>', 'Owner read/write, group read, others none.'],
          ['chmod +x <script>', 'Make a file executable.'],
          ['chown user:group <file>', 'Change owner and group.'],
          ['sudo <cmd>', 'Run one command as root.'],
          ['id', 'Your user, group IDs and group list.']
        ] },
        { title: 'Processes and system', items: [
          ['uname -a', 'Kernel and architecture.'],
          ['lscpu  |  free -h  |  df -h', 'CPU facts, memory use, disk free space.'],
          ['lsblk', 'Block devices and mount points as a tree.'],
          ['ps aux | grep <name>', 'Find a process.'],
          ['top  |  htop', 'Live process view (htop may need installing).'],
          ['kill <pid>  |  kill -9 <pid>', 'Ask a process to stop; -9 forces it.', 'caution'],
          ['systemctl status <unit>', 'State of a service. Also start, stop, restart, enable.'],
          ['journalctl -u <unit> -f', 'Follow one service\'s log.'],
          ['dmesg | tail', 'Latest kernel messages (USB, disks, drivers).'],
          ['lsusb  |  lspci', 'List USB and PCI devices.']
        ] },
        { title: 'Network', items: [
          ['ip addr  |  ip route', 'Addresses and routing table.'],
          ['ss -tulpn', 'Listening TCP/UDP ports and their processes.'],
          ['ping -c 4 <host>', 'Four echo requests, then stop.'],
          ['curl -I <url>', 'Fetch response headers only.'],
          ['dig <name>', 'DNS query with full detail.'],
          ['lsof -i :<port>', 'What is using a port.'],
          ['ssh user@host  |  scp <file> user@host:<dir>', 'Remote shell and file copy over SSH.']
        ] },
        { title: 'Packages (by family)', items: [
          ['sudo apt update && sudo apt upgrade', 'Debian, Ubuntu and relatives.'],
          ['sudo dnf upgrade', 'Fedora, RHEL and relatives.'],
          ['sudo pacman -Syu', 'Arch and relatives.'],
          ['man <cmd>  |  <cmd> --help', 'Manual page or short usage.']
        ] }
      ]
    },
    macos: {
      label: 'macOS',
      groups: [
        { title: 'Files and folders', items: [
          ['ls -lah', 'Long listing with hidden files and readable sizes.'],
          ['open .  |  open -a <App> <file>', 'Open Finder here, or a file in a chosen app.'],
          ['cp -R <src> <dst>', 'Copy a folder tree.'],
          ['mv <src> <dst>', 'Move or rename.'],
          ['rm -r <path>', 'Delete a folder tree. It skips the Trash.', 'caution'],
          ['mdfind "<name>"', 'Spotlight search from the shell.'],
          ['mdls <file>', 'Spotlight metadata for a file.'],
          ['shasum -a 256 <file>', 'SHA-256 checksum of a file.'],
          ['ditto <src> <dst>', 'Copy keeping Mac metadata and resource forks.'],
          ['du -sh * | sort -h', 'Size of each item here, smallest to largest.']
        ] },
        { title: 'Clipboard and text', items: [
          ['<cmd> | pbcopy', 'Send output to the clipboard.'],
          ['pbpaste', 'Print the clipboard.'],
          ['grep -rn "text" .', 'Search recursively with line numbers.'],
          ['plutil -p <file.plist>', 'Show a property list readably.'],
          ['screencapture -i shot.png', 'Interactive screenshot to a file.']
        ] },
        { title: 'System', items: [
          ['sw_vers', 'macOS version and build.'],
          ['system_profiler SPHardwareDataType', 'Model, chip, memory and serial summary.'],
          ['pmset -g batt', 'Battery level and power source.'],
          ['caffeinate -d', 'Keep the display awake until you press Ctrl-C.'],
          ['softwareupdate -l', 'List available system updates.'],
          ['top -o cpu', 'Live processes sorted by CPU.'],
          ['kill <pid>  |  kill -9 <pid>', 'Ask a process to stop; -9 forces it.', 'caution'],
          ['launchctl list', 'Loaded launchd jobs and services.'],
          ['log show --last 5m', 'Unified log from the last five minutes.']
        ] },
        { title: 'Disks', items: [
          ['diskutil list', 'Disks, partitions and volumes.'],
          ['diskutil info <disk>', 'Detail for one disk or volume.'],
          ['diskutil eraseDisk <fmt> <name> <disk>', 'Wipe and reformat an entire disk. Check the disk name twice.', 'caution'],
          ['df -h', 'Free space per mounted volume.'],
          ['hdiutil attach <file.dmg>', 'Mount a disk image from the shell.'],
          ['tmutil listbackups', 'Time Machine backups known to this Mac.']
        ] },
        { title: 'Network', items: [
          ['ipconfig getifaddr en0', 'This Mac\'s IP on the first interface (often Wi-Fi).'],
          ['networksetup -listallhardwareports', 'Network interfaces and their device names.'],
          ['scutil --dns', 'Resolver configuration in detail.'],
          ['sudo dscacheutil -flushcache; sudo killall -HUP mDNSResponder', 'Flush the DNS cache.'],
          ['lsof -i :<port>', 'What is using a port.'],
          ['curl -I <url>', 'Fetch response headers only.'],
          ['ping -c 4 <host>', 'Four echo requests, then stop.']
        ] },
        { title: 'Tools', items: [
          ['xcode-select --install', 'Install the command-line developer tools.'],
          ['man <cmd>', 'Manual page.'],
          ['defaults read <domain>', 'Read an app\'s stored preferences.'],
          ['which -a <name>', 'Every match for a command on PATH.']
        ] }
      ]
    }
  };

  function guessOS() {
    const p = ((navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || navigator.userAgent || '').toLowerCase();
    if (/mac|iphone|ipad/.test(p)) return 'macos';
    if (/linux|x11|cros|android/.test(p)) return 'linux';
    return 'windows';
  }

  function buildReference() {
    const searchId = nextId('ref-search');
    let os = guessOS();
    const search = h('input', { type: 'search', id: searchId, placeholder: 'Filter commands, e.g. dns, port, copy', autocomplete: 'off', spellcheck: 'false' });
    const list = h('div', null);
    const count = h('p', { class: 'hint', role: 'status', 'aria-live': 'polite' });
    const osKeys = Object.keys(REF).concat(['all']);
    const buttons = osKeys.map(function (k) {
      const b = h('button', { type: 'button', 'aria-pressed': String(k === os), text: k === 'all' ? 'All' : REF[k].label });
      b.addEventListener('click', function () {
        os = k;
        buttons.forEach(function (x) { x.setAttribute('aria-pressed', String(x === b)); });
        render();
      });
      return b;
    });

    function render() {
      const q = search.value.trim().toLowerCase();
      clear(list);
      let n = 0;
      (os === 'all' ? Object.keys(REF) : [os]).forEach(function (k) {
        REF[k].groups.forEach(function (g) {
          const items = g.items.filter(function (it) { return !q || (it[0] + ' ' + it[1] + ' ' + g.title).toLowerCase().indexOf(q) >= 0; });
          if (!items.length) return;
          n += items.length;
          const dl = h('dl', { class: 'cmds' });
          items.forEach(function (it) {
            dl.appendChild(h('dt', null, [h('code', { text: it[0] }), it[2] === 'caution' ? h('span', { class: 'caution', text: 'caution' }) : null]));
            dl.appendChild(h('dd', { text: it[1] }));
          });
          list.appendChild(h('section', { class: 'card refgroup', 'aria-label': REF[k].label + ': ' + g.title }, [
            h('h3', null, [g.title, os === 'all' ? h('span', { class: 'os', text: REF[k].label }) : null]),
            dl
          ]));
        });
      });
      if (!n) list.appendChild(h('p', { class: 'empty-state', text: 'No commands match "' + search.value.trim() + '".' }));
      count.textContent = n + (n === 1 ? ' command' : ' commands');
    }

    search.addEventListener('input', render);
    render();

    return h('div', null, [
      h('div', { class: 'panel-head' }, [
        h('h2', { text: 'Quick reference' }),
        h('p', { text: 'Short cheat sheets for everyday commands. <angle brackets> are placeholders. Entries marked caution delete or overwrite data, so read them twice before running.' })
      ]),
      h('div', { class: 'row' }, [
        h('div', { class: 'seg', role: 'group', 'aria-label': 'Operating system' }, buttons)
      ]),
      h('div', { class: 'section-gap' }, [field('Filter', search, searchId), count]),
      h('div', { class: 'section-gap' }, list)
    ]);
  }

  /* ---------------------------------------------------------------- */
  /* Shell: tabs + panels                                               */
  /* ---------------------------------------------------------------- */

  /* ---------------------------------------------------------------- */
  /* Notes panel                                                        */
  /* ---------------------------------------------------------------- */

  function buildNotes() {
    let list = [];
    let selected = -1;
    let dirty = false;

    const fileInput = h('input', { type: 'file', accept: '.json,application/json', class: 'visually-hidden', id: nextId('notes-file') });
    const importBtn = h('button', { type: 'button', class: 'btn primary', text: 'Import notes file' });
    const newBtn = h('button', { type: 'button', class: 'btn', text: 'New note' });
    const exportBtn = h('button', { type: 'button', class: 'btn', text: 'Export notes file', disabled: true });
    const searchId = nextId('notes-search');
    const search = h('input', { type: 'search', id: searchId, placeholder: 'Search notes', autocomplete: 'off', disabled: true });
    const statusEl = h('div', { class: 'status', role: 'status', 'aria-live': 'polite',
      text: 'Notes live on the ECU drive. In the ECU shell run `ecu notes export notes.json`, then import that file here.' });
    const listEl = h('ul', { class: 'notes-list', role: 'listbox', 'aria-label': 'Notes' });
    const titleEl = h('h3', { class: 'notes-title' });
    const bodyId = nextId('notes-body');
    const body = h('textarea', { id: bodyId, class: 'notes-body', spellcheck: 'true', disabled: true,
      placeholder: 'Select or create a note', 'aria-label': 'Note text' });

    function setDirty(v) {
      dirty = v;
      exportBtn.disabled = list.length === 0;
      exportBtn.textContent = dirty ? 'Export notes file (unsaved changes)' : 'Export notes file';
    }

    function renderList() {
      clear(listEl);
      const shown = ECU.notes.search(list, search.value);
      shown.forEach(function (n) {
        const idx = list.indexOf(n);
        const li = h('li', { role: 'option', tabindex: '0', 'aria-selected': idx === selected ? 'true' : 'false',
          class: idx === selected ? 'selected' : null }, [
          h('span', { class: 'notes-item-title', text: n.title }),
          h('span', { class: 'notes-item-id', text: n.id })
        ]);
        li.addEventListener('click', function () { select(idx); });
        li.addEventListener('keydown', function (e) { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); select(idx); } });
        listEl.appendChild(li);
      });
      if (!shown.length && list.length) listEl.appendChild(h('li', { class: 'hint', text: 'No notes match.' }));
      search.disabled = list.length === 0;
    }

    function select(idx) {
      selected = idx;
      const n = list[idx];
      titleEl.textContent = n ? n.title : '';
      body.value = n ? n.body : '';
      body.disabled = !n;
      renderList();
    }

    body.addEventListener('input', function () {
      const n = list[selected];
      if (!n) return;
      n.body = body.value;
      n.title = ECU.notes.titleOf(n.body, n.id);
      n.modified = Math.floor(Date.now() / 1000);
      titleEl.textContent = n.title;
      setDirty(true);
      renderList();
    });

    importBtn.addEventListener('click', function () { fileInput.click(); });
    fileInput.addEventListener('change', function () {
      const f = fileInput.files && fileInput.files[0];
      if (!f) return;
      if (dirty && !window.confirm('Discard unsaved changes and import this file?')) { fileInput.value = ''; return; }
      f.text().then(function (text) {
        const r = ECU.notes.parseExport(text);
        if (!r.ok) { statusEl.className = 'status err'; statusEl.textContent = '✗ ' + r.error; return; }
        list = r.notes;
        selected = -1;
        statusEl.className = 'status ok';
        statusEl.textContent = '✓ Imported ' + list.length + ' note' + (list.length === 1 ? '' : 's') + ' from ' + f.name +
          (r.skipped ? ' (' + r.skipped + ' skipped)' : '') + '. Edits stay in this page until you export.';
        setDirty(false);
        select(list.length ? 0 : -1);
      });
      fileInput.value = '';
    });

    newBtn.addEventListener('click', function () {
      const title = window.prompt('Title for the new note');
      if (!title || !title.trim()) return;
      list = ECU.notes.create(list, title, '', Math.floor(Date.now() / 1000));
      setDirty(true);
      select(list.length - 1);
      body.focus();
    });

    exportBtn.addEventListener('click', function () {
      // A download the user starts; nothing is kept in the browser.
      const blob = new Blob([ECU.notes.serialize(list)], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = h('a', { href: url, download: 'ecu-notes.json' });
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(function () { URL.revokeObjectURL(url); }, 1000);
      setDirty(false);
      statusEl.className = 'status ok';
      statusEl.textContent = '✓ Exported to this computer’s Downloads folder (all notes, as plain text). Move it to the ECU drive and run `ecu notes import ecu-notes.json --overwrite`, then delete the downloaded copy.';
    });

    search.addEventListener('input', renderList);
    window.addEventListener('beforeunload', function (e) { if (dirty) { e.preventDefault(); e.returnValue = ''; } });

    return h('section', { class: 'panel-body' }, [
      h('h2', { text: 'Notes' }),
      h('p', { class: 'lede', text: 'Read and edit the notes from your ECU drive. This page stores nothing: changes stay here until you export a notes file.' }),
      h('div', { class: 'row' }, [importBtn, newBtn, exportBtn, fileInput]),
      statusEl,
      field('Search', search, searchId),
      h('div', { class: 'notes-grid' }, [listEl, h('div', { class: 'notes-editor' }, [titleEl, body])])
    ]);
  }

  const PANELS = [
    { id: 'overview', title: 'Overview', build: buildOverview },
    { id: 'checksum', title: 'Checksum', build: buildChecksum },
    { id: 'json', title: 'JSON', build: buildJson },
    { id: 'units', title: 'Units', build: buildConverter },
    { id: 'notes', title: 'Notes', build: buildNotes },
    { id: 'reference', title: 'Quick reference', build: buildReference }
  ];

  function buildShell() {
    const tabs = [];
    const panels = [];

    function select(i, focus) {
      tabs.forEach(function (t, j) {
        const on = i === j;
        t.setAttribute('aria-selected', String(on));
        t.tabIndex = on ? 0 : -1;
        panels[j].hidden = !on;
      });
      if (focus) tabs[i].focus();
      try { history.replaceState(null, '', '#' + PANELS[i].id); } catch (e) { /* file:// may refuse; harmless */ }
    }

    const tablist = h('div', { class: 'tabs', role: 'tablist', 'aria-label': 'ECU Pocket OS tools' });
    PANELS.forEach(function (p, i) {
      const tab = h('button', { type: 'button', role: 'tab', id: 'tab-' + p.id, 'aria-controls': 'panel-' + p.id, 'aria-selected': 'false', tabindex: '-1', text: p.title });
      tab.addEventListener('click', function () { select(i, false); });
      tab.addEventListener('keydown', function (e) {
        let to = -1;
        if (e.key === 'ArrowRight') to = (i + 1) % PANELS.length;
        else if (e.key === 'ArrowLeft') to = (i - 1 + PANELS.length) % PANELS.length;
        else if (e.key === 'Home') to = 0;
        else if (e.key === 'End') to = PANELS.length - 1;
        if (to >= 0) { e.preventDefault(); select(to, true); }
      });
      tabs.push(tab);
      tablist.appendChild(tab);
      panels.push(h('section', { class: 'panel', role: 'tabpanel', id: 'panel-' + p.id, 'aria-labelledby': 'tab-' + p.id, hidden: '' }, p.build()));
    });

    const main = h('main', { id: 'main', tabindex: '-1' }, panels);
    const footer = h('footer', { class: 'foot' }, [
      h('span', { text: '\u00a9 MECU Interactive. All rights reserved. ECU Pocket OS ' + CONFIG.version + ' ' + CONFIG.stage + '.' }),
      h('span', { text: 'Offline by design: no network requests, nothing stored in this browser.' })
    ]);

    const start = Math.max(0, PANELS.map(function (p) { return p.id; }).indexOf((location.hash || '').slice(1)));
    select(start, false);
    return [tablist, main, footer];
  }

  function init() {
    const app = document.getElementById('app');
    clear(app);
    app.appendChild(h('div', { class: 'shell' }, [buildHeader()].concat(buildShell())));
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init); else init();
})();
