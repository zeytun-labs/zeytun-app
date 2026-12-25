<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    AppWindowIcon,
    ArrowRight02Icon,
    EthernetPortIcon,
    GlobeIcon,
    PlugSocketIcon,
  } from "@hugeicons/core-free-icons";
  import { isAppKind, type RuleMatch } from "$lib/core/rules";
  import { appIcon, askAppIcon } from "./apps.svelte";

  let { rule, large = false }: { rule: RuleMatch; large?: boolean } = $props();

  const isApp = $derived(isAppKind(rule.kind));
  const image = $derived(isApp ? appIcon(rule) : null);
  $effect(() => {
    if (isApp) askAppIcon(rule);
  });

  const icon = $derived(
    isApp
      ? AppWindowIcon
      : rule.kind === "FINAL"
        ? ArrowRight02Icon
        : rule.kind === "IP-CIDR" || rule.kind === "GEOIP"
          ? EthernetPortIcon
          : rule.kind === "DEST-PORT" || rule.kind === "IN-PORT" || rule.kind === "PROTOCOL"
            ? PlugSocketIcon
            : GlobeIcon,
  );
</script>

{#if image}
  <img src={image} alt="" class="shrink-0 object-contain {large ? 'size-10' : 'size-6'}" />
{:else}
  <span
    aria-hidden="true"
    class="bg-muted flex shrink-0 items-center justify-center {large
      ? 'size-10 rounded-xl'
      : 'size-6 rounded-lg'}"
  >
    <HugeiconsIcon {icon} class="text-muted-foreground {large ? 'size-5.5' : 'size-3.5'}" />
  </span>
{/if}
