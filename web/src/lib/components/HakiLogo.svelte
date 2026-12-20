<script lang="ts">
  import { onMount } from 'svelte';

  export type LogoMode = 'idle' | 'reveal' | 'orbital' | 'listening' | 'complete';

  let {
    size = 34,
    mode = 'idle',
    hovered = false,
    uid = 'haki-logo',
  }: {
    size?: number;
    mode?: LogoMode;
    hovered?: boolean;
    uid?: string;
  } = $props();

  function kuficBarPath(cx: number, cy: number, halfW: number, halfH: number): string {
    const h = Math.max(halfW + 1, halfH);
    const top = cy - h;
    const bot = cy + h;
    return `M ${cx} ${top} L ${cx + halfW} ${top + halfW} L ${cx + halfW} ${bot - halfW} L ${cx} ${bot} L ${cx - halfW} ${bot - halfW} L ${cx - halfW} ${top + halfW} Z`;
  }

  function easeOutCubic(x: number): number {
    return 1 - Math.pow(1 - Math.min(1, Math.max(0, x)), 3);
  }

  function easeOutBack(x: number): number {
    const t = Math.min(1, Math.max(0, x));
    const c1 = 1.70158;
    const c3 = c1 + 1;
    return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
  }

  const octPoints = Array.from({ length: 8 }, (_, i) => {
    const a = (i * Math.PI) / 4 + Math.PI / 8;
    return `${(200 + Math.cos(a) * 112).toFixed(1)},${(200 + Math.sin(a) * 112).toFixed(1)}`;
  }).join(' ');

  let barLPath = $state(kuficBarPath(168, 200, 8.5, 34));
  let barCPath = $state(kuficBarPath(200, 200, 9.0, 58));
  let barRPath = $state(kuficBarPath(232, 200, 8.5, 34));
  let barColorL = $state('#c8963e');
  let barColorC = $state('#c8963e');
  let barColorR = $state('#c8963e');
  let barOpacityC = $state(1);
  let barOpacityS = $state(1);

  let tealA = $state('#0a5c54');
  let tealB = $state('#0b635b');
  let sheenOpA = $state(0);
  let sheenOpB = $state(0);
  let sheenOffA = $state(0);
  let sheenOffB = $state(0);
  let sheenDash = $state('130 670');

  let starTransform = $state('');
  let starOpacity = $state(1);
  let sqATransform = $state('');
  let sqBTransform = $state('rotate(45 200 200)');
  let overOpacity = $state(1);
  let glowOpacity = $state(0);

  let octOpacity = $state(0);
  let octTransform = $state('');

  let hoverPulse = false;
  let hoverT = 0;
  let hoverMix = 0;
  let modeStart = 0;
  let lastMode: LogoMode = 'idle';
  let prevHovered = false;

  $effect(() => {
    if (hovered && !prevHovered) {
      hoverPulse = true;
      hoverT = 0;
    }
    prevHovered = hovered;
  });

  onMount(() => {
    let raf = 0;
    let sim = 0;
    let lastTs = 0;
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

    function frame(ts: number) {
      if (!lastTs) lastTs = ts;
      const dt = Math.min(0.05, (ts - lastTs) / 1000);
      lastTs = ts;

      if (mode !== lastMode) {
        lastMode = mode;
        modeStart = sim;
      }

      if (reduced) {
        barLPath = kuficBarPath(168, 200, 8.5, 34);
        barCPath = kuficBarPath(200, 200, 9.0, 58);
        barRPath = kuficBarPath(232, 200, 8.5, 34);
        return;
      }

      sim += dt;
      const elapsed = sim - modeStart;
      hoverMix += ((hovered ? 1 : 0) - hoverMix) * Math.min(1, dt * 11);

      // Reset frame defaults
      starTransform = '';
      starOpacity = 1;
      sqATransform = '';
      sqBTransform = 'rotate(45 200 200)';
      overOpacity = 1;
      barOpacityC = 1;
      barOpacityS = 1;
      octOpacity = 0;
      octTransform = '';
      glowOpacity = 0;
      sheenOpA = 0;
      sheenOpB = 0;
      sheenDash = '130 670';
      tealA = '#0a5c54';
      tealB = '#0b635b';
      barColorL = '#c8963e';
      barColorC = '#c8963e';
      barColorR = '#c8963e';

      if (mode === 'reveal') {
        const pStar = easeOutCubic(elapsed / 0.75);
        const pBars = easeOutBack((elapsed - 0.35) / 0.55);
        const pSide = easeOutBack((elapsed - 0.45) / 0.5);
        const scale = 0.88 + 0.12 * pStar;
        starTransform = `translate(200 200) scale(${scale.toFixed(4)}) translate(-200 -200)`;
        starOpacity = Math.min(1, elapsed / 0.25);
        barOpacityC = elapsed > 0.35 ? Math.min(1, (elapsed - 0.35) / 0.2) : 0;
        barOpacityS = elapsed > 0.45 ? Math.min(1, (elapsed - 0.45) / 0.2) : 0;
        barCPath = kuficBarPath(200, 200, 9.0, 12 + 46 * pBars);
        barLPath = kuficBarPath(168, 200, 8.5, 10 + 24 * pSide);
        barRPath = kuficBarPath(232, 200, 8.5, 10 + 24 * pSide);
      } else if (mode === 'orbital') {
        const off1 = -((elapsed * 300) % 800);
        const off2 = -((elapsed * 300 + 400) % 800);
        sheenDash = '130 670';
        sheenOpA = 0.92;
        sheenOpB = 0.92;
        sheenOffA = off1;
        sheenOffB = off2;
        const wL = 0.5 + 0.5 * Math.sin(elapsed * 4.8);
        const wC = 0.5 + 0.5 * Math.sin(elapsed * 4.8 - 0.85);
        const wR = 0.5 + 0.5 * Math.sin(elapsed * 4.8 - 1.7);
        barLPath = kuficBarPath(168, 200, 8.5, 24 + 18 * wL);
        barCPath = kuficBarPath(200, 200, 9.0, 42 + 22 * wC);
        barRPath = kuficBarPath(232, 200, 8.5, 24 + 18 * wR);
        barColorL = wL > 0.65 ? '#e8be6a' : '#c8963e';
        barColorC = wC > 0.65 ? '#e8be6a' : '#c8963e';
        barColorR = wR > 0.65 ? '#e8be6a' : '#c8963e';
      } else if (mode === 'listening') {
        const hL = 28 + 16 * (0.5 + 0.5 * Math.sin(elapsed * 4.5 + 0.2) * Math.cos(elapsed * 1.9));
        const hC = 44 + 22 * (0.5 + 0.5 * Math.sin(elapsed * 5.3 + 1.3));
        const hR = 26 + 17 * (0.5 + 0.5 * Math.sin(elapsed * 4.9 + 2.6) * Math.sin(elapsed * 2.1));
        barLPath = kuficBarPath(168, 200, 8.5, hL);
        barCPath = kuficBarPath(200, 200, 9.0, hC);
        barRPath = kuficBarPath(232, 200, 8.5, hR);
        const breath = 1 + 0.015 * Math.sin(elapsed * 2.3);
        starTransform = `translate(200 200) scale(${breath.toFixed(4)}) translate(-200 -200)`;
        const energy = Math.max(0, (hL + hC + hR - 98) / 55);
        glowOpacity = 0.16 + 0.34 * energy;
        const off = -((elapsed * 130) % 800);
        sheenDash = '95 705';
        sheenOpA = 0.55;
        sheenOpB = 0.65;
        sheenOffA = off - 400;
        sheenOffB = off;
      } else if (mode === 'complete') {
        const hit = elapsed < 0.78 ? Math.sin((elapsed / 0.78) * Math.PI) : 0;
        const ringP = easeOutCubic(elapsed / 1.15);
        octOpacity = elapsed < 1.15 ? (1 - ringP) * 0.88 : 0;
        const rScale = 0.96 + 0.44 * ringP;
        octTransform = `translate(200 200) scale(${rScale.toFixed(3)}) translate(-200 -200)`;
        barLPath = kuficBarPath(168, 200, 8.5, 34 + 12 * hit);
        barCPath = kuficBarPath(200, 200, 9.0, 58 + 14 * hit);
        barRPath = kuficBarPath(232, 200, 8.5, 34 + 12 * hit);
        const gold = hit > 0.2 ? '#e8be6a' : '#c8963e';
        barColorL = gold;
        barColorC = gold;
        barColorR = gold;
        glowOpacity = 0.1 + 0.45 * hit;
        const bump = 1 + 0.03 * hit;
        starTransform = `translate(200 200) scale(${bump.toFixed(4)}) translate(-200 -200)`;
      } else {
        // Idle + Hover C (Brass pinstripe glint + bar lift, zero rotation)
        let p = 0;
        if (hoverPulse) {
          hoverT += dt;
          p = Math.min(1, hoverT / 0.68);
          if (p >= 1) {
            hoverPulse = false;
            p = 0;
          }
        }
        const lift = hoverPulse ? Math.sin(p * Math.PI) : 0;
        barLPath = kuficBarPath(168, 200, 8.5, 34 + 6 * lift + 4 * hoverMix);
        barCPath = kuficBarPath(200, 200, 9.0, 58 + 7 * lift + 4 * hoverMix);
        barRPath = kuficBarPath(232, 200, 8.5, 34 + 6 * lift + 4 * hoverMix);
        if (hoverPulse) {
          sheenOpA = lift;
          sheenOpB = lift;
          sheenOffA = -p * 800;
          sheenOffB = -(p * 800 + 200);
        }
        if (lift > 0.2 || hoverMix > 0.35) {
          barColorL = '#e8be6a';
          barColorC = '#e8be6a';
          barColorR = '#e8be6a';
          tealA = '#0c6c63';
          tealB = '#0e776e';
        }
        glowOpacity = 0.3 * lift + 0.14 * hoverMix;
      }

      raf = requestAnimationFrame(frame);
    }

    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  });
</script>

<svg
  width={size}
  height={size}
  viewBox="20 20 360 360"
  role="img"
  aria-label="Haki logo"
  style="display:block;flex-shrink:0;"
>
  <title>Haki interlocking Damascus Qashani star logo</title>
  <defs>
    <clipPath id="over-{uid}">
      <rect x="200" y="91" width="74" height="40" />
      <rect x="269" y="200" width="40" height="74" />
      <rect x="126" y="269" width="74" height="40" />
      <rect x="91" y="126" width="40" height="74" />
    </clipPath>
    <radialGradient id="glow-{uid}" cx="50%" cy="50%" r="50%">
      <stop offset="0%" stop-color="#c8963e" stop-opacity="0.38" />
      <stop offset="100%" stop-color="#c8963e" stop-opacity="0" />
    </radialGradient>
  </defs>

  <circle cx="200" cy="200" r="78" fill="url(#glow-{uid})" opacity={glowOpacity} />
  <polygon
    points={octPoints}
    fill="none"
    stroke="#e8be6a"
    stroke-width="2.6"
    opacity={octOpacity}
    transform={octTransform}
  />

  <g transform={starTransform} opacity={starOpacity}>
    <!-- Square A base -->
    <g transform={sqATransform}>
      <path d="M 96 96 H 304 V 304 H 96 Z M 126 126 V 274 H 274 V 126 Z" fill-rule="evenodd" fill={tealA} />
      <rect x="100.5" y="100.5" width="199" height="199" fill="none" stroke="#c8963e" stroke-width="2.4" />
      <rect x="121.5" y="121.5" width="157" height="157" fill="none" stroke="#c8963e" stroke-width="2.4" />
      <rect
        x="100.5" y="100.5" width="199" height="199"
        fill="none" stroke="#f3cf7a" stroke-width="3.4" stroke-linecap="round"
        stroke-dasharray={sheenDash} stroke-dashoffset={sheenOffA} opacity={sheenOpA}
      />
    </g>

    <!-- Diamond B -->
    <g transform={sqBTransform}>
      <rect x="96" y="96" width="208" height="208" fill="none" stroke="#0e1214" stroke-width="7" />
      <rect x="126" y="126" width="148" height="148" fill="none" stroke="#0e1214" stroke-width="7" />
      <path d="M 96 96 H 304 V 304 H 96 Z M 126 126 V 274 H 274 V 126 Z" fill-rule="evenodd" fill={tealB} />
      <rect x="100.5" y="100.5" width="199" height="199" fill="none" stroke="#c8963e" stroke-width="2.4" />
      <rect x="121.5" y="121.5" width="157" height="157" fill="none" stroke="#c8963e" stroke-width="2.4" />
      <rect
        x="100.5" y="100.5" width="199" height="199"
        fill="none" stroke="#f3cf7a" stroke-width="3.4" stroke-linecap="round"
        stroke-dasharray={sheenDash} stroke-dashoffset={sheenOffB} opacity={sheenOpB}
      />
    </g>

    <!-- 4 alternating Square A OVER Diamond B weave crossings -->
    <g clip-path="url(#over-{uid})" opacity={overOpacity}>
      <g transform={sqATransform}>
        <rect x="96" y="96" width="208" height="208" fill="none" stroke="#0e1214" stroke-width="7" />
        <rect x="126" y="126" width="148" height="148" fill="none" stroke="#0e1214" stroke-width="7" />
        <path d="M 96 96 H 304 V 304 H 96 Z M 126 126 V 274 H 274 V 126 Z" fill-rule="evenodd" fill={tealA} />
        <rect x="100.5" y="100.5" width="199" height="199" fill="none" stroke="#c8963e" stroke-width="2.4" />
        <rect x="121.5" y="121.5" width="157" height="157" fill="none" stroke="#c8963e" stroke-width="2.4" />
        <rect
          x="100.5" y="100.5" width="199" height="199"
          fill="none" stroke="#f3cf7a" stroke-width="3.4" stroke-linecap="round"
          stroke-dasharray={sheenDash} stroke-dashoffset={sheenOffA} opacity={sheenOpA}
        />
      </g>
    </g>
  </g>

  <!-- 3 Kufic beveled acoustic bars -->
  <g>
    <path d={barLPath} fill={barColorL} opacity={barOpacityS} />
    <path d={barCPath} fill={barColorC} opacity={barOpacityC} />
    <path d={barRPath} fill={barColorR} opacity={barOpacityS} />
  </g>
</svg>
