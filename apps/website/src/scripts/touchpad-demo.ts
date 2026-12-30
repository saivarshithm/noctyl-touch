// Interactive browser simulation of the Noctyl Touch engine.
// Mirrors crates/core/src/engine.rs: right edge -> volume, left edge -> brightness,
// top zones -> tap actions, center -> one-stroke draw templates.

const pad = document.querySelector<HTMLElement>('[data-demo-pad]');
if (pad) {
  const armBtn = document.querySelector<HTMLButtonElement>('[data-demo-arm]');
  const statusEl = document.querySelector<HTMLElement>('[data-demo-status]');
  const actionEl = document.querySelector<HTMLElement>('[data-hud-action]');
  const fillEl = document.querySelector<HTMLElement>('[data-hud-fill]');
  const valueEl = document.querySelector<HTMLElement>('[data-hud-value]');
  const logEl = document.querySelector<HTMLElement>('[data-demo-log]');
  const traceEl = document.querySelector<SVGPolylineElement>('[data-demo-trace]');

  const ACTIVATION_KEYS = new Set(['ControlRight', 'ShiftRight', 'AltRight', 'ControlLeft', 'ShiftLeft', 'AltLeft']);

  let keyArmed = false;
  let pointerArmed = false;
  let dragging = false;
  let mode: 'idle' | 'volume' | 'brightness' | 'tap' | 'draw' = 'idle';
  let volume = 62;
  let brightness = 74;
  let lastY = 0;
  let points: string[] = [];
  let startZone = -1;

  const clamp = (n: number, lo = 0, hi = 100) => Math.max(lo, Math.min(hi, n));

  function setArmed() {
    const armed = keyArmed || pointerArmed;
    pad!.classList.toggle('armed', armed);
    if (statusEl) statusEl.textContent = armed ? 'ARMED · release to restore normal touchpad' : 'Hold Right Ctrl / Shift / Alt or press the button';
    if (armBtn) armBtn.textContent = armed ? 'Armed' : 'Hold to arm';
    if (!armed) {
      dragging = false;
      mode = 'idle';
      points = [];
      if (traceEl) traceEl.setAttribute('points', '');
    }
  }

  function log(message: string) {
    if (!logEl) return;
    const line = document.createElement('div');
    line.className = 'log-line';
    line.textContent = message;
    logEl.prepend(line);
    while (logEl.children.length > 4) logEl.lastElementChild?.remove();
  }

  function setHud(action: string, value: number) {
    if (actionEl) actionEl.textContent = action;
    if (fillEl) fillEl.style.width = `${value}%`;
    if (valueEl) valueEl.textContent = `${Math.round(value)}%`;
  }

  function classify(pointsAttr: string[]): string | null {
    if (pointsAttr.length < 8) return null;
    const pts = pointsAttr.map((p) => p.split(',').map(Number));
    const xs = pts.map((p) => p[0]);
    const ys = pts.map((p) => p[1]);
    const minX = Math.min(...xs), maxX = Math.max(...xs);
    const minY = Math.min(...ys), maxY = Math.max(...ys);
    const w = maxX - minX, h = maxY - minY;
    if (w < 28 || h < 20) return null;
    const first = pts[0], last = pts[pts.length - 1];
    const mid = pts[Math.floor(pts.length / 2)];
    const span = Math.max(w, h);
    // Circle: closed loop, start and end near each other, wide + tall
    if (Math.hypot(first[0] - last[0], first[1] - last[1]) < span * 0.35 && w / h > 0.6 && w / h < 1.7) {
      return 'circle';
    }
    // V: starts high, dips low in middle, ends high
    if (mid[1] - Math.min(first[1], last[1]) > h * 0.4 && Math.abs(first[1] - last[1]) < h * 0.4) {
      return 'v';
    }
    // Z: top-left -> top-right -> bottom-left -> bottom-right
    if (Math.abs(first[1] - mid[1]) < span * 0.35 && last[1] - mid[1] > h * 0.35) {
      return 'z';
    }
    return null;
  }

  const local = (e: PointerEvent) => {
    const rect = pad!.getBoundingClientRect();
    return { x: e.clientX - rect.left, y: e.clientY - rect.top, w: rect.width, h: rect.height };
  };

  pad.addEventListener('pointerdown', (e) => {
    if (!keyArmed && !pointerArmed) return;
    const { x, y, w, h } = local(e);
    dragging = true;
    lastY = y;
    points = [`${x.toFixed(0)},${y.toFixed(0)}`];
    if (x > w * 0.88) mode = 'volume';
    else if (x < w * 0.12) mode = 'brightness';
    else if (y < h * 0.22) {
      mode = 'tap';
      startZone = Math.min(3, Math.floor((x / w) * 4));
    } else mode = 'draw';
    pad.setPointerCapture(e.pointerId);
  });

  pad.addEventListener('pointermove', (e) => {
    if (!dragging || (!keyArmed && !pointerArmed)) return;
    const { x, y, w } = local(e);
    if (mode === 'volume' || mode === 'brightness') {
      const delta = (lastY - y) / Math.max(1, w) * 180;
      lastY = y;
      if (mode === 'volume') {
        volume = clamp(volume + delta);
        setHud('Volume', volume);
      } else {
        brightness = clamp(brightness + delta);
        setHud('Brightness', brightness);
      }
      log(`${mode === 'volume' ? 'Right edge → media.volume' : 'Left edge → system.brightness'} (${delta >= 0 ? '+' : ''}${delta.toFixed(1)})`);
    } else if (mode === 'draw') {
      points.push(`${x.toFixed(0)},${y.toFixed(0)}`);
      if (traceEl) traceEl.setAttribute('points', points.join(' '));
    }
  });

  pad.addEventListener('pointerup', () => {
    if (!dragging) return;
    dragging = false;
    if (mode === 'tap') {
      const names = ['Prev', 'Play/Pause', 'Next', 'Mute'];
      const name = names[Math.max(0, startZone)];
      log(`Top zone ${startZone + 1}/4 → ${name}`);
      setHud(name, 100);
      pad.querySelectorAll<HTMLElement>('.tp-zones span').forEach((el, i) => {
        el.classList.toggle('active', i === startZone);
        window.setTimeout(() => el.classList.remove('active'), 420);
      });
    } else if (mode === 'draw') {
      const gesture = classify(points);
      if (gesture) log(`Draw "${gesture}" → action triggered`);
      else log('Stroke too short — try v, z, or circle');
      window.setTimeout(() => {
        points = [];
        if (traceEl) traceEl.setAttribute('points', '');
      }, 500);
    }
    mode = 'idle';
  });

  armBtn?.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    pointerArmed = true;
    setArmed();
  });
  const releaseButton = () => {
    if (pointerArmed) {
      pointerArmed = false;
      setArmed();
    }
  };
  window.addEventListener('pointerup', releaseButton);
  window.addEventListener('pointercancel', releaseButton);
  window.addEventListener('blur', () => {
    keyArmed = false;
    pointerArmed = false;
    setArmed();
  });

  window.addEventListener('keydown', (e) => {
    if (!ACTIVATION_KEYS.has(e.code) || e.repeat) return;
    keyArmed = true;
    setArmed();
  });
  window.addEventListener('keyup', (e) => {
    if (!ACTIVATION_KEYS.has(e.code)) return;
    keyArmed = false;
    setArmed();
  });

  setHud('Volume', volume);
}
