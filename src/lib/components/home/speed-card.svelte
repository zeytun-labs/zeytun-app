<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowDown02Icon, ArrowUp02Icon } from "@hugeicons/core-free-icons";
  import { area, curveMonotoneX, line } from "d3-shape";
  import {
    coreGetExternalIpInfo,
    coreGetLocalNetworkInfo,
    type IpInfo,
  } from "$lib/core/api";
  import {
    dashboardStore,
    formatSpeed,
    type SpeedDataPoint,
  } from "$lib/stores/dashboardStore.svelte";
  import { cubicOut } from "svelte/easing";
  import { prefersReducedMotion, Tween } from "svelte/motion";
  import { powerStore } from "$lib/stores/power.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import Rolling from "$lib/components/rolling.svelte";
  import HomeCard from "./home-card.svelte";

  const down = $derived(formatSpeed(dashboardStore.globalDownloadSpeed));
  const up = $derived(formatSpeed(dashboardStore.globalUploadSpeed));
  const connections = $derived(
    dashboardStore.processes.reduce((sum, p) => sum + p.activeConnections, 0),
  );
  const apps = $derived(
    dashboardStore.processes.filter((p) => p.activeConnections > 0).length,
  );

  let ip = $state<IpInfo | null>(null);
  let ipLoading = $state(true);
  let network = $state<string | null>(null);

  // The address the world sees changes with the server, so look it up again
  // after each start, server or mode change.
  $effect(() => {
    if (!profileStore.isRunning) return;
    void profileStore.getDefaultPolicy()?.selected_member_tag;
    void profileStore.outboundMode;
    let cancelled = false;
    ipLoading = true;
    coreGetExternalIpInfo()
      .then((info) => !cancelled && (ip = info))
      .catch(() => !cancelled && (ip = null))
      .finally(() => !cancelled && (ipLoading = false));
    coreGetLocalNetworkInfo()
      .then((info) => !cancelled && (network = info?.name ?? null))
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  });

  let width = $state(0);
  let height = $state(0);
  const history = $derived(dashboardStore.speedHistory);
  // Leave headroom, and never let a few idle bytes fill the chart.
  const peak = Tween.of(
    () => Math.max(50_000, ...history.map((p) => Math.max(p.download, p.upload))) * 1.15,
    { duration: prefersReducedMotion.current ? 0 : 600, easing: cubicOut },
  );
  const y = (bytes: number) => height - 3 - (bytes / peak.current) * (height - 6);

  // The newest point is drawn just past the right edge and the whole drawing
  // glides there until the next one is due. Only the finished drawing moves,
  // so this costs no repaint.
  const step = $derived(width / Math.max(1, history.length - 2));
  const x = (_: SpeedDataPoint, i: number) => i * step;
  let strip = $state<HTMLElement | null>(null);
  const DOTS = 7;
  let ticks = 0;
  let dots = $state(0);
  $effect(() => {
    const [before, last] = history.slice(-2);
    if (!strip || !before || !last) return;
    // The dots belong to the background of the drawing: keep them in step.
    dots = -((++ticks * step) % DOTS);
    const glide = strip.animate([{ transform: "none" }, { transform: `translateX(${-step}px)` }], {
      duration: prefersReducedMotion.current
        ? 0
        : Math.min(2000, Math.max(300, last.date.getTime() - before.date.getTime())),
      fill: "forwards",
    });
    return () => glide.cancel();
  });

  const downLine = $derived(
    line<SpeedDataPoint>().x(x).y((p) => y(p.download)).curve(curveMonotoneX)(history) ?? "",
  );
  const upLine = $derived(
    line<SpeedDataPoint>().x(x).y((p) => y(p.upload)).curve(curveMonotoneX)(history) ?? "",
  );
  const downArea = $derived(
    area<SpeedDataPoint>().x(x).y0(height).y1((p) => y(p.download)).curve(curveMonotoneX)(history) ?? "",
  );
</script>

{#snippet speed(label: string, icon: typeof ArrowDown02Icon, color: string, value: { value: string; unit: string })}
  <div class="w-30">
    <div class="text-muted-foreground flex items-center gap-1.5 text-[13px]">
      <HugeiconsIcon {icon} class="size-4 {color}" />
      {label}
    </div>
    <div class="mt-1 flex items-baseline gap-1.5">
      <span class="text-[28px] leading-8 font-semibold tracking-tight tabular-nums"><Rolling value={value.value} /></span>
      <span class="text-muted-foreground text-[13px]">{value.unit}</span>
    </div>
  </div>
{/snippet}

{#snippet fact(label: string, value: string)}
  <div class="flex min-w-0 items-baseline gap-1.5">
    <dt class="text-muted-foreground shrink-0">{label}</dt>
    <dd class="truncate font-medium tabular-nums">{value}</dd>
  </div>
{/snippet}

<HomeCard label="Speed" class="h-67 shrink-0 overflow-hidden">
  <div class="flex gap-5 px-5 pt-5">
    {@render speed("Download", ArrowDown02Icon, "text-chart-1", down)}
    {@render speed("Upload", ArrowUp02Icon, "text-chart-2", up)}
  </div>

  <div
    class="mt-2 min-h-0 flex-1 overflow-hidden transition-opacity duration-500 {powerStore.phase === 'on' ? '' : 'opacity-25'}"
    bind:clientWidth={width}
    bind:clientHeight={height}
    aria-hidden="true"
  >
    {#if width > 0 && height > 0}
      <div bind:this={strip} class="will-change-transform" style:width="{width + step}px">
        <svg width={width + step} {height} class="block">
          <defs>
            <pattern id="speed-dots" width={DOTS} height={DOTS} patternUnits="userSpaceOnUse" patternTransform="translate({dots} 0)">
              <circle cx="2" cy="2" r="1" fill="var(--chart-1)" />
            </pattern>
            <linearGradient id="speed-fade" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0" stop-color="#fff" stop-opacity="0.75" />
              <stop offset="1" stop-color="#fff" stop-opacity="0.15" />
            </linearGradient>
            <mask id="speed-mask">
              <rect width={width + step} {height} fill="url(#speed-fade)" />
            </mask>
          </defs>
          <path d={downArea} fill="url(#speed-dots)" mask="url(#speed-mask)" />
          <path d={downLine} fill="none" stroke="var(--chart-1)" stroke-width="2" />
          <path d={upLine} fill="none" stroke="var(--chart-2)" stroke-width="2" />
        </svg>
      </div>
    {/if}
  </div>

  <dl class="border-border flex h-12 shrink-0 items-center gap-7 border-t px-5 text-[13px]">
    {@render fact(
      "Public IP",
      ipLoading ? "Checking…" : ip ? `${ip.emoji} ${ip.ip}`.trim() : "Unknown",
    )}
    {@render fact("Network", network ?? "Unknown")}
    {@render fact("Connections", String(connections))}
    {@render fact("Apps", String(apps))}
  </dl>
</HomeCard>
