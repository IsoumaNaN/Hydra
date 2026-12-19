import { memo, useEffect, useRef, useState, type CSSProperties } from 'react';
import {
  THEME_ARTWORKS,
  buildLocalImageUrl,
  resolveActiveEffect,
  type CustomBgPosition,
  type ThemeEffectId,
  type ThemePresetId,
} from '../lib/themes';

export interface ThemeBackdropProps {
  preset: ThemePresetId;
  effectsEnabled: boolean;
  customBgImage?: string | null;
  customBgOpacity?: number;
  customBgBlur?: number;
  customBgPosition?: CustomBgPosition;
  customEffect?: ThemeEffectId;
  customAccent?: string;
}

const POSITION_MAP: Record<CustomBgPosition, string> = {
  right: 'right center',
  center: 'center center',
  top: 'center top',
  left: 'left center',
};

interface ArtworkTreatment {
  opacity: number;
  scrim: string;
  vignette: string;
}

const ARTWORK_TREATMENTS: Record<
  'anime-waifu' | 'christmas' | 'tet',
  ArtworkTreatment
> = {
  'anime-waifu': {
    opacity: 0.56,
    scrim:
      'linear-gradient(90deg, rgba(18, 21, 30, 0.82) 0%, rgba(18, 21, 30, 0.52) 48%, rgba(18, 21, 30, 0.16) 76%, rgba(18, 21, 30, 0.06) 100%)',
    vignette:
      'radial-gradient(ellipse 92% 92% at 68% 48%, transparent 58%, rgba(14, 17, 25, 0.36) 100%)',
  },
  christmas: {
    opacity: 0.56,
    scrim:
      'linear-gradient(90deg, rgba(14, 21, 21, 0.82) 0%, rgba(14, 21, 21, 0.52) 50%, rgba(14, 21, 21, 0.18) 76%, rgba(14, 21, 21, 0.08) 100%)',
    vignette:
      'radial-gradient(ellipse 92% 92% at 70% 50%, transparent 58%, rgba(10, 16, 16, 0.38) 100%)',
  },
  tet: {
    opacity: 0.58,
    scrim:
      'linear-gradient(90deg, rgba(26, 15, 16, 0.82) 0%, rgba(26, 15, 16, 0.50) 48%, rgba(26, 15, 16, 0.15) 76%, rgba(26, 15, 16, 0.06) 100%)',
    vignette:
      'radial-gradient(ellipse 92% 92% at 70% 50%, transparent 58%, rgba(20, 11, 12, 0.36) 100%)',
  },
};

const MINIMAL_WASHES: Partial<Record<ThemePresetId, string>> = {
  sakura:
    'radial-gradient(circle at 86% 16%, rgba(212, 138, 166, 0.10) 0%, transparent 52%), radial-gradient(circle at 72% 84%, rgba(155, 142, 196, 0.07) 0%, transparent 48%)',
  cyberpunk:
    'radial-gradient(circle at 88% 14%, rgba(125, 207, 255, 0.09) 0%, transparent 50%), radial-gradient(circle at 74% 86%, rgba(154, 165, 206, 0.06) 0%, transparent 46%)',
  aurora:
    'radial-gradient(circle at 84% 16%, rgba(118, 181, 176, 0.10) 0%, transparent 54%), radial-gradient(circle at 64% 82%, rgba(130, 154, 184, 0.07) 0%, transparent 48%)',
  forest:
    'radial-gradient(circle at 86% 18%, rgba(143, 185, 150, 0.09) 0%, transparent 52%), radial-gradient(circle at 74% 84%, rgba(196, 176, 130, 0.06) 0%, transparent 46%)',
};

const BundledArtworkBackdrop = memo(function BundledArtworkBackdrop({
  preset,
}: {
  preset: 'anime-waifu' | 'christmas' | 'tet';
}) {
  const src = THEME_ARTWORKS[preset];
  const treatment = ARTWORK_TREATMENTS[preset];
  if (!src) return null;

  return (
    <div className="absolute inset-0 overflow-hidden">
      <img
        src={src}
        alt=""
        aria-hidden="true"
        draggable={false}
        decoding="async"
        className="h-full w-full object-cover"
        style={{
          objectPosition: 'right center',
          opacity: treatment.opacity,
        }}
      />
      <div
        className="absolute inset-0"
        style={{ background: treatment.scrim }}
      />
      <div
        className="absolute inset-0"
        style={{ background: treatment.vignette }}
      />
    </div>
  );
});

const CustomBackdropScene = memo(function CustomBackdropScene({
  customBgImage,
  customBgOpacity = 0.42,
  customBgBlur = 2,
  customBgPosition = 'right',
  customAccent = '#d88aa4',
}: {
  customBgImage?: string | null;
  customBgOpacity?: number;
  customBgBlur?: number;
  customBgPosition?: CustomBgPosition;
  customAccent?: string;
}) {
  const [imgFailed, setImgFailed] = useState(false);
  const resolvedUrl = buildLocalImageUrl(customBgImage);

  useEffect(() => {
    setImgFailed(false);
  }, [resolvedUrl]);

  const clampedOpacity = Math.max(0, Math.min(1, customBgOpacity));
  const clampedBlur = Math.max(0, Math.min(24, customBgBlur));

  if (resolvedUrl && !imgFailed) {
    const imgStyle: CSSProperties = {
      opacity: clampedOpacity,
      objectPosition: POSITION_MAP[customBgPosition] ?? 'right center',
      filter: clampedBlur > 0 ? `blur(${clampedBlur}px)` : undefined,
      transform: clampedBlur > 0 ? 'scale(1.04)' : undefined,
    };

    return (
      <div className="absolute inset-0 overflow-hidden">
        <img
          src={resolvedUrl}
          alt=""
          aria-hidden="true"
          draggable={false}
          decoding="async"
          onError={() => setImgFailed(true)}
          className="h-full w-full object-cover"
          style={imgStyle}
        />
        <div
          className="absolute inset-0"
          style={{
            background:
              'linear-gradient(90deg, rgba(14, 16, 22, 0.84) 0%, rgba(14, 16, 22, 0.52) 52%, rgba(14, 16, 22, 0.22) 100%)',
          }}
        />
        <div
          className="absolute inset-0"
          style={{
            background: `radial-gradient(circle at 86% 18%, color-mix(in srgb, ${customAccent} 12%, transparent), transparent 52%)`,
          }}
        />
      </div>
    );
  }

  return (
    <div
      className="absolute inset-0"
      style={{
        background: `
          radial-gradient(circle at 86% 18%, color-mix(in srgb, ${customAccent} 11%, transparent) 0%, transparent 52%),
          radial-gradient(circle at 70% 84%, color-mix(in srgb, ${customAccent} 7%, transparent) 0%, transparent 48%)
        `,
      }}
    />
  );
});

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  size: number;
  alpha: number;
  baseAlpha: number;
  rotation: number;
  vRot: number;
  phase: number;
  phaseSpeed: number;
  variant: number;
  color: string;
}

const PARTICLE_COUNTS: Record<Exclude<ThemeEffectId, 'none'>, number> = {
  sakura: 14,
  snow: 20,
  tet: 14,
  sparkles: 14,
  fireflies: 12,
};

function spawnParticle(
  effect: Exclude<ThemeEffectId, 'none'>,
  w: number,
  h: number,
  initial: boolean,
): Particle {
  const rand = Math.random;

  if (effect === 'sakura') {
    const colors = ['#e8b8c9', '#d89ab0', '#f0d4df'];
    return {
      x: w * (0.44 + rand() * 0.58),
      y: initial ? rand() * h : -10 - rand() * 24,
      vx: -(5 + rand() * 8),
      vy: 9 + rand() * 10,
      size: 2.6 + rand() * 2.2,
      alpha: 0.20 + rand() * 0.16,
      baseAlpha: 0.20 + rand() * 0.16,
      rotation: rand() * Math.PI * 2,
      vRot: (rand() - 0.5) * 0.75,
      phase: rand() * Math.PI * 2,
      phaseSpeed: 0.7 + rand() * 0.6,
      variant: 0,
      color: colors[Math.floor(rand() * colors.length)],
    };
  }

  if (effect === 'snow') {
    const depth = rand();
    return {
      x: w * (0.38 + rand() * 0.64),
      y: initial ? rand() * h : -6 - rand() * 18,
      vx: -(2 + rand() * 4),
      vy: 8 + depth * 12,
      size: 0.9 + depth * 1.4,
      alpha: 0.16 + depth * 0.22,
      baseAlpha: 0.16 + depth * 0.22,
      rotation: 0,
      vRot: 0,
      phase: rand() * Math.PI * 2,
      phaseSpeed: 0.55 + rand() * 0.6,
      variant: depth > 0.72 ? 1 : 0,
      color: depth > 0.7 ? '#eef4f7' : '#cad8de',
    };
  }

  if (effect === 'tet') {
    const isPetal = rand() < 0.45;
    if (isPetal) {
      return {
        x: w * (0.48 + rand() * 0.54),
        y: initial ? rand() * h : -10 - rand() * 20,
        vx: -(4 + rand() * 7),
        vy: 8 + rand() * 9,
        size: 2.4 + rand() * 1.9,
        alpha: 0.20 + rand() * 0.16,
        baseAlpha: 0.20 + rand() * 0.16,
        rotation: rand() * Math.PI * 2,
        vRot: (rand() - 0.5) * 0.7,
        phase: rand() * Math.PI * 2,
        phaseSpeed: 0.7 + rand() * 0.5,
        variant: 0,
        color: rand() > 0.35 ? '#dfc07c' : '#d6ad5c',
      };
    }
    return {
      x: w * (0.46 + rand() * 0.54),
      y: initial ? rand() * h : h + 6 + rand() * 16,
      vx: (rand() - 0.5) * 4,
      vy: -(5 + rand() * 7),
      size: 1.0 + rand() * 1.3,
      alpha: 0.18 + rand() * 0.18,
      baseAlpha: 0.18 + rand() * 0.18,
      rotation: 0,
      vRot: 0,
      phase: rand() * Math.PI * 2,
      phaseSpeed: 1.1 + rand() * 0.9,
      variant: 1,
      color: '#ebd094',
    };
  }

  if (effect === 'sparkles') {
    const colors = ['#c6d8ec', '#e2cad6', '#cbd5e1'];
    const isStar = rand() < 0.35;
    return {
      x: w * (0.45 + rand() * 0.53),
      y: rand() * h,
      vx: (rand() - 0.5) * 2.5,
      vy: -(2.5 + rand() * 4.5),
      size: isStar ? 2.2 + rand() * 1.8 : 0.9 + rand() * 1.0,
      alpha: 0.18,
      baseAlpha: 0.18 + rand() * 0.18,
      rotation: rand() * Math.PI,
      vRot: (rand() - 0.5) * 0.25,
      phase: rand() * Math.PI * 2,
      phaseSpeed: 0.9 + rand() * 0.9,
      variant: isStar ? 1 : 0,
      color: colors[Math.floor(rand() * colors.length)],
    };
  }

  // fireflies
  const colors = ['#b7d6bc', '#d4c896', '#9fc2a4'];
  return {
    x: w * (0.48 + rand() * 0.50),
    y: h * (0.14 + rand() * 0.78),
    vx: (rand() - 0.5) * 6,
    vy: (rand() - 0.5) * 5,
    size: 1.2 + rand() * 1.3,
    alpha: 0.2,
    baseAlpha: 0.18 + rand() * 0.20,
    rotation: 0,
    vRot: 0,
    phase: rand() * Math.PI * 2,
    phaseSpeed: 0.7 + rand() * 0.7,
    variant: 0,
    color: colors[Math.floor(rand() * colors.length)],
  };
}

function leftFadeFactor(x: number, width: number): number {
  const start = width * 0.32;
  const full = width * 0.54;
  if (x <= start) return 0;
  if (x >= full) return 1;
  return (x - start) / (full - start);
}

function drawPetal(
  ctx: CanvasRenderingContext2D,
  p: Particle,
  alpha: number,
) {
  ctx.save();
  ctx.translate(p.x, p.y);
  ctx.rotate(p.rotation);
  const tumble = 0.5 + 0.5 * Math.abs(Math.cos(p.phase));
  ctx.scale(1, tumble);
  ctx.globalAlpha = alpha;
  ctx.fillStyle = p.color;

  const s = p.size;
  ctx.beginPath();
  ctx.moveTo(0, -s);
  ctx.bezierCurveTo(s * 0.78, -s * 0.72, s * 0.82, s * 0.45, 0, s);
  ctx.bezierCurveTo(-s * 0.82, s * 0.45, -s * 0.78, -s * 0.72, 0, -s);
  ctx.fill();
  ctx.restore();
}

function drawStarGlint(
  ctx: CanvasRenderingContext2D,
  p: Particle,
  alpha: number,
) {
  ctx.save();
  ctx.translate(p.x, p.y);
  ctx.rotate(p.rotation);
  ctx.globalAlpha = alpha;
  ctx.fillStyle = p.color;
  const r = p.size;
  const inner = r * 0.22;
  ctx.beginPath();
  ctx.moveTo(0, -r);
  ctx.quadraticCurveTo(inner * 0.4, -inner * 0.4, r, 0);
  ctx.quadraticCurveTo(inner * 0.4, inner * 0.4, 0, r);
  ctx.quadraticCurveTo(-inner * 0.4, inner * 0.4, -r, 0);
  ctx.quadraticCurveTo(-inner * 0.4, -inner * 0.4, 0, -r);
  ctx.fill();
  ctx.restore();
}

const ParticleCanvas = memo(function ParticleCanvas({
  effect,
}: {
  effect: Exclude<ThemeEffectId, 'none'>;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d', { alpha: true });
    if (!ctx) return;

    const mediaQuery = window.matchMedia('(prefers-reduced-motion: reduce)');

    let width = canvas.clientWidth || 750;
    let height = canvas.clientHeight || 490;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);

    const resize = () => {
      width = canvas.clientWidth || 750;
      height = canvas.clientHeight || 490;
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(height * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    resize();

    const resizeObserver =
      typeof ResizeObserver !== 'undefined' ? new ResizeObserver(resize) : null;
    resizeObserver?.observe(canvas);

    const count = PARTICLE_COUNTS[effect];
    const particles: Particle[] = Array.from({ length: count }, () =>
      spawnParticle(effect, width, height, true),
    );

    let rafId: number | null = null;
    let lastTime = performance.now();
    let stopped = false;

    const step = (now: number) => {
      if (stopped) return;
      if (document.hidden || mediaQuery.matches) {
        rafId = null;
        return;
      }

      const dt = Math.min(0.05, Math.max(0.001, (now - lastTime) / 1000));
      lastTime = now;

      ctx.clearRect(0, 0, width, height);

      for (let i = 0; i < particles.length; i++) {
        const p = particles[i];
        p.phase += p.phaseSpeed * dt;

        if (effect === 'sakura') {
          p.x += (p.vx + Math.sin(p.phase) * 5) * dt;
          p.y += p.vy * dt;
          p.rotation += p.vRot * dt;
          if (p.y > height + 14 || p.x < width * 0.28) {
            particles[i] = spawnParticle(effect, width, height, false);
            continue;
          }
          const alpha = p.baseAlpha * leftFadeFactor(p.x, width);
          if (alpha > 0.01) drawPetal(ctx, p, alpha);
        } else if (effect === 'snow') {
          p.x += (p.vx + Math.sin(p.phase) * 6) * dt;
          p.y += p.vy * dt;
          if (p.y > height + 8 || p.x < width * 0.28) {
            particles[i] = spawnParticle(effect, width, height, false);
            continue;
          }
          const alpha = p.baseAlpha * leftFadeFactor(p.x, width);
          if (alpha <= 0.01) continue;

          ctx.save();
          ctx.globalAlpha = alpha;
          if (p.variant === 1) {
            const g = ctx.createRadialGradient(p.x, p.y, 0, p.x, p.y, p.size * 2.1);
            g.addColorStop(0, p.color);
            g.addColorStop(1, 'rgba(255,255,255,0)');
            ctx.fillStyle = g;
            ctx.beginPath();
            ctx.arc(p.x, p.y, p.size * 2.1, 0, Math.PI * 2);
            ctx.fill();
          } else {
            ctx.fillStyle = p.color;
            ctx.beginPath();
            ctx.arc(p.x, p.y, p.size, 0, Math.PI * 2);
            ctx.fill();
          }
          ctx.restore();
        } else if (effect === 'tet') {
          if (p.variant === 1) {
            p.x += (p.vx + Math.sin(p.phase) * 3) * dt;
            p.y += p.vy * dt;
            if (p.y < -10) {
              particles[i] = spawnParticle(effect, width, height, false);
              continue;
            }
            const pulse = 0.35 + 0.65 * Math.abs(Math.sin(p.phase));
            const alpha = p.baseAlpha * pulse * leftFadeFactor(p.x, width);
            if (alpha <= 0.01) continue;

            ctx.save();
            ctx.globalAlpha = alpha;
            ctx.fillStyle = p.color;
            ctx.beginPath();
            ctx.arc(p.x, p.y, p.size, 0, Math.PI * 2);
            ctx.fill();
            ctx.restore();
          } else {
            p.x += (p.vx + Math.sin(p.phase) * 4.5) * dt;
            p.y += p.vy * dt;
            p.rotation += p.vRot * dt;
            if (p.y > height + 14 || p.x < width * 0.28) {
              particles[i] = spawnParticle(effect, width, height, false);
              continue;
            }
            const alpha = p.baseAlpha * leftFadeFactor(p.x, width);
            if (alpha > 0.01) drawPetal(ctx, p, alpha);
          }
        } else if (effect === 'sparkles') {
          p.x += (p.vx + Math.sin(p.phase * 0.6) * 2.5) * dt;
          p.y += p.vy * dt;
          p.rotation += p.vRot * dt;
          if (p.y < -10) {
            p.y = height + 8;
            p.x = width * (0.45 + Math.random() * 0.53);
          }
          const pulse = 0.25 + 0.75 * Math.abs(Math.sin(p.phase));
          const alpha = p.baseAlpha * pulse * leftFadeFactor(p.x, width);
          if (alpha <= 0.01) continue;

          if (p.variant === 1) {
            drawStarGlint(ctx, p, alpha);
          } else {
            ctx.save();
            ctx.globalAlpha = alpha;
            ctx.fillStyle = p.color;
            ctx.beginPath();
            ctx.arc(p.x, p.y, p.size, 0, Math.PI * 2);
            ctx.fill();
            ctx.restore();
          }
        } else {
          // fireflies
          p.x += (p.vx + Math.cos(p.phase * 0.7) * 5) * dt;
          p.y += (p.vy + Math.sin(p.phase * 0.5) * 4) * dt;

          if (p.x < width * 0.44) p.vx = Math.abs(p.vx);
          if (p.x > width - 12) p.vx = -Math.abs(p.vx);
          if (p.y < 18) p.vy = Math.abs(p.vy);
          if (p.y > height - 18) p.vy = -Math.abs(p.vy);

          const breathe = 0.2 + 0.8 * (0.5 + 0.5 * Math.sin(p.phase));
          const alpha = p.baseAlpha * breathe * leftFadeFactor(p.x, width);
          if (alpha <= 0.01) continue;

          ctx.save();
          ctx.globalAlpha = alpha;
          const halo = ctx.createRadialGradient(p.x, p.y, 0, p.x, p.y, p.size * 3.8);
          halo.addColorStop(0, p.color);
          halo.addColorStop(0.38, p.color);
          halo.addColorStop(1, 'rgba(143, 185, 150, 0)');
          ctx.fillStyle = halo;
          ctx.beginPath();
          ctx.arc(p.x, p.y, p.size * 3.8, 0, Math.PI * 2);
          ctx.fill();
          ctx.restore();
        }
      }

      rafId = requestAnimationFrame(step);
    };

    const startLoop = () => {
      if (stopped || document.hidden || mediaQuery.matches || rafId !== null) return;
      lastTime = performance.now();
      rafId = requestAnimationFrame(step);
    };

    const handleVisibility = () => {
      if (document.hidden) {
        if (rafId !== null) {
          cancelAnimationFrame(rafId);
          rafId = null;
        }
      } else {
        startLoop();
      }
    };

    const handleMotionPref = () => {
      if (mediaQuery.matches) {
        if (rafId !== null) {
          cancelAnimationFrame(rafId);
          rafId = null;
        }
        ctx.clearRect(0, 0, width, height);
      } else {
        resize();
        startLoop();
      }
    };

    document.addEventListener('visibilitychange', handleVisibility);
    mediaQuery.addEventListener('change', handleMotionPref);
    startLoop();

    return () => {
      stopped = true;
      if (rafId !== null) cancelAnimationFrame(rafId);
      resizeObserver?.disconnect();
      document.removeEventListener('visibilitychange', handleVisibility);
      mediaQuery.removeEventListener('change', handleMotionPref);
    };
  }, [effect]);

  return (
    <canvas
      ref={canvasRef}
      className="pointer-events-none absolute inset-0 h-full w-full"
    />
  );
});

export const ThemeBackdrop = memo(function ThemeBackdrop({
  preset,
  effectsEnabled,
  customBgImage,
  customBgOpacity = 0.42,
  customBgBlur = 2,
  customBgPosition = 'right',
  customEffect = 'none',
  customAccent = '#d88aa4',
}: ThemeBackdropProps) {
  const activeEffect = resolveActiveEffect(preset, effectsEnabled, customEffect);
  const minimalWash = MINIMAL_WASHES[preset];

  if (preset === 'default' && activeEffect === 'none') {
    return null;
  }

  return (
    <div
      aria-hidden="true"
      style={{
        position: 'absolute',
        inset: 0,
        overflow: 'hidden',
        pointerEvents: 'none',
        zIndex: 0,
        borderRadius: 'inherit',
      }}
    >
      {(preset === 'anime-waifu' ||
        preset === 'christmas' ||
        preset === 'tet') && <BundledArtworkBackdrop preset={preset} />}

      {minimalWash && (
        <div
          className="absolute inset-0"
          style={{ background: minimalWash }}
        />
      )}

      {preset === 'custom' && (
        <CustomBackdropScene
          customBgImage={customBgImage}
          customBgOpacity={customBgOpacity}
          customBgBlur={customBgBlur}
          customBgPosition={customBgPosition}
          customAccent={customAccent}
        />
      )}

      {activeEffect !== 'none' && <ParticleCanvas effect={activeEffect} />}
    </div>
  );
});

export default ThemeBackdrop;
