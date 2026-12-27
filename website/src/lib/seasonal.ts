/**
 * Seasonal easter eggs on the landing page, based on the visitor's local date.
 * In season, clicking the hero logo toggles the effect.
 *
 * - 31 December to 15 January: New Year. Party hat and fireworks, with a short show on page load.
 * - 1 to 30 December: Christmas. Santa hat and snowfall that piles up at the bottom of the window.
 * - Otherwise: nothing, and the logo is not a button.
 */

type Season = "newyear" | "xmas" | null;

/** An effect draws one frame; `dt` is the elapsed time in 60 fps frames. */
type Effect = (ctx: CanvasRenderingContext2D, dt: number) => void;

const NEW_YEAR_SHOW_MS = 8000;
const COLORS = ["#4ef2d0", "#40b4ff", "#ffd54f", "#ff6b9d", "#b388ff", "#ff8a50"];

function seasonFor(date: Date): Season {
  const month = date.getMonth();
  const day = date.getDate();
  if ((month === 11 && day === 31) || (month === 0 && day <= 15)) return "newyear";
  return month === 11 ? "xmas" : null;
}

const PILE_COLUMN_PX = 6;
/** The pile stops growing here, so that it never buries the page. */
const PILE_MAX_PX = 60;

/** Snow lying along the bottom of the window: one height per column. */
function snowPile() {
  const heights: number[] = [];

  /** Height of the pile under `x`. */
  const at = (x: number) => heights[Math.floor(x / PILE_COLUMN_PX)] ?? 0;

  /** Adds a landed flake as a low mound, so that the surface stays smooth. */
  const add = (x: number, r: number) => {
    const column = Math.floor(x / PILE_COLUMN_PX);
    for (let offset = -3; offset <= 3; offset++) {
      const i = column + offset;
      if (i < 0 || i * PILE_COLUMN_PX >= innerWidth) continue;
      const rise = r * 0.8 * (1 - Math.abs(offset) / 4);
      heights[i] = Math.min((heights[i] ?? 0) + rise, PILE_MAX_PX);
    }
  };

  const draw = (ctx: CanvasRenderingContext2D) => {
    ctx.beginPath();
    ctx.moveTo(0, innerHeight);
    for (let x = 0; x <= innerWidth + PILE_COLUMN_PX; x += PILE_COLUMN_PX) {
      ctx.lineTo(x + PILE_COLUMN_PX / 2, innerHeight - at(x));
    }
    ctx.lineTo(innerWidth + PILE_COLUMN_PX, innerHeight);
    ctx.fill();
  };

  return { at, add, draw };
}

function snow(): Effect {
  const pile = snowPile();
  const flakes = Array.from({ length: 140 }, () => ({
    x: Math.random() * innerWidth,
    // Above the window, so the snow falls in from the top instead of appearing all at once.
    y: -5 - Math.random() * innerHeight,
    r: 1 + Math.random() * 3,
    v: 0.5 + Math.random() * 1.5,
    p: Math.random() * Math.PI * 2,
  }));
  return (ctx, dt) => {
    ctx.clearRect(0, 0, innerWidth, innerHeight);
    ctx.fillStyle = "rgba(255,255,255,0.85)";
    for (const f of flakes) {
      f.y += f.v * dt;
      f.p += 0.02 * dt;
      f.x += Math.sin(f.p) * 0.5 * dt;
      if (f.y >= innerHeight - pile.at(f.x)) {
        pile.add(f.x, f.r);
        f.y = -5;
        f.x = Math.random() * innerWidth;
      }
      ctx.beginPath();
      ctx.arc(f.x, f.y, f.r, 0, Math.PI * 2);
      ctx.fill();
    }
    pile.draw(ctx);
  };
}

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  color: string;
  life: number;
}

function fireworks(): Effect {
  const rockets: (Particle & { burstY: number })[] = [];
  let sparks: Particle[] = [];
  let untilLaunch = 0;
  const pick = () => COLORS[Math.floor(Math.random() * COLORS.length)];

  const launch = () => {
    rockets.push({
      x: innerWidth * (0.1 + Math.random() * 0.8),
      y: innerHeight,
      vx: (Math.random() - 0.5) * 1.5,
      vy: -(9 + Math.random() * 3),
      color: pick(),
      life: 1,
      burstY: innerHeight * (0.12 + Math.random() * 0.33),
    });
  };

  const burst = (x: number, y: number, color: string) => {
    for (let i = 0; i < 70; i++) {
      const angle = Math.random() * Math.PI * 2;
      const speed = Math.sqrt(Math.random()) * 5;
      sparks.push({ x, y, vx: Math.cos(angle) * speed, vy: Math.sin(angle) * speed, color, life: 1 });
    }
  };

  const draw = (ctx: CanvasRenderingContext2D, p: Particle, width: number) => {
    ctx.globalAlpha = Math.max(p.life, 0);
    ctx.strokeStyle = p.color;
    ctx.lineWidth = width;
    ctx.beginPath();
    ctx.moveTo(p.x - p.vx * 3, p.y - p.vy * 3);
    ctx.lineTo(p.x, p.y);
    ctx.stroke();
  };

  return (ctx, dt) => {
    ctx.clearRect(0, 0, innerWidth, innerHeight);
    ctx.lineCap = "round";
    untilLaunch -= dt;
    if (untilLaunch <= 0) {
      launch();
      untilLaunch = 25 + Math.random() * 40;
    }
    for (let i = rockets.length - 1; i >= 0; i--) {
      const r = rockets[i];
      r.x += r.vx * dt;
      r.y += r.vy * dt;
      r.vy += 0.08 * dt;
      draw(ctx, r, 2.5);
      if (r.y <= r.burstY || r.vy >= 0) {
        burst(r.x, r.y, r.color);
        rockets.splice(i, 1);
      }
    }
    for (const s of sparks) {
      s.x += s.vx * dt;
      s.y += s.vy * dt;
      s.vx *= 0.97 ** dt;
      s.vy = s.vy * 0.97 ** dt + 0.06 * dt;
      s.life -= 0.013 * dt;
      draw(ctx, s, 2);
    }
    sparks = sparks.filter((s) => s.life > 0);
    ctx.globalAlpha = 1;
  };
}

/** Runs an effect on a full-screen, click-through canvas. Returns the function that removes it. */
function play(effect: Effect): () => void {
  const canvas = document.createElement("canvas");
  canvas.setAttribute("aria-hidden", "true");
  canvas.style.cssText = "position:fixed;inset:0;width:100%;height:100%;pointer-events:none;z-index:9999";
  document.body.appendChild(canvas);
  const ctx = canvas.getContext("2d")!;
  const dpr = window.devicePixelRatio || 1;
  const resize = () => {
    canvas.width = innerWidth * dpr;
    canvas.height = innerHeight * dpr;
  };
  resize();
  addEventListener("resize", resize);

  let last = performance.now();
  let raf = requestAnimationFrame(function frame(now) {
    // Capped so that a backgrounded tab does not jump ahead on return.
    const dt = Math.min(Math.max(now - last, 0) / (1000 / 60), 3);
    last = now;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    effect(ctx, dt);
    raf = requestAnimationFrame(frame);
  });

  return () => {
    cancelAnimationFrame(raf);
    removeEventListener("resize", resize);
    canvas.remove();
  };
}

export function startSeason() {
  const season = seasonFor(new Date());
  if (!season) return;
  document.documentElement.classList.add(season);

  const toggles = document.querySelectorAll<HTMLElement>("[data-effect-toggle]");
  if (toggles.length === 0) return;

  const effect = season === "newyear" ? fireworks : snow;
  const label = season === "newyear" ? "Toggle fireworks" : "Toggle snowfall";
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
  // Without motion the click does nothing, so those visitors only get the greeting.
  const [greeting, invitation] =
    season === "newyear"
      ? ["Happy new year! 🎆", "Happy new year! Click for fireworks 🎆"]
      : ["Merry Christmas! 🎄", "Merry Christmas! Click for snow ❄️"];
  let stop: (() => void) | null = null;
  let showTimer: number | undefined;

  function setRunning(running: boolean) {
    clearTimeout(showTimer);
    stop?.();
    stop = running ? play(effect()) : null;
    toggles.forEach((t) => t.setAttribute("aria-pressed", String(running)));
  }

  function toggle() {
    if (stop) setRunning(false);
    else if (!reducedMotion.matches) setRunning(true);
  }

  toggles.forEach((t) => {
    t.setAttribute("role", "button");
    t.setAttribute("tabindex", "0");
    t.setAttribute("aria-label", label);
    t.setAttribute("aria-pressed", "false");
    t.addEventListener("click", toggle);
    t.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        toggle();
      }
    });
  });

  // The preference can change while the page is open.
  function applyMotionPreference() {
    toggles.forEach((t) => (t.dataset.tooltip = reducedMotion.matches ? greeting : invitation));
    if (reducedMotion.matches) setRunning(false);
  }
  applyMotionPreference();
  reducedMotion.addEventListener("change", applyMotionPreference);

  if (season === "newyear" && !reducedMotion.matches) {
    setRunning(true);
    showTimer = window.setTimeout(() => setRunning(false), NEW_YEAR_SHOW_MS);
  }
}
