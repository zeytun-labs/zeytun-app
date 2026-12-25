<script lang="ts">
  import { onMount } from "svelte";
  import { FIELD } from "$lib/components/servers/look";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Spinner } from "$lib/components/ui/spinner";
  import { Switch } from "$lib/components/ui/switch";
  import { monthText } from "$lib/about";
  import {
    coreGetLocalNetworkInfo,
    coreNetworkPolicyGet,
    coreNetworkPolicySet,
    coreSetAllowLan,
    coreSetConnectionAsk,
    helperInstalled,
    helperUninstall,
    type TrafficKind,
  } from "$lib/core/api";
  import { geoipStore } from "$lib/stores/geoip.svelte";
  import { powerStore } from "$lib/stores/power.svelte";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { appToast } from "$lib/toast";
  import { isValidListenPort } from "./validation";
  import Pick from "./pick.svelte";
  import Row from "./row.svelte";
  import Section from "./section.svelte";

  const local = $derived(profileStore.profile?.local_proxy);
  const FAILED = "Couldn't change this setting";

  // --- Port ---
  let port = $derived(String(powerStore.port));
  let portProblem = $state<string | null>(null);

  async function savePort() {
    const typed = port.trim();
    if (typed === String(powerStore.port)) {
      portProblem = null;
      return;
    }
    if (!isValidListenPort(typed)) {
      portProblem = "Write a number between 1 and 65535.";
      return;
    }
    try {
      await powerStore.setPort(Number(typed));
    } catch (error) {
      port = String(powerStore.port);
      appToast.error(error, { title: "Couldn't change the port" });
    }
  }

  // --- Other devices, and asking ---
  // Shown at once; the profile has the last word when it is read back.
  let allowLan = $derived(local?.listen === "0.0.0.0");
  let ask = $derived(local?.connection_ask?.enabled ?? false);
  let ip = $state<string | null>(null);
  const lanHint = $derived(
    ip
      ? `Phones and TVs on your Wi-Fi can connect to ${ip}, port ${powerStore.port}.`
      : `Phones and TVs on your Wi-Fi can use port ${powerStore.port} of this computer.`,
  );

  async function setAllowLan(on: boolean) {
    allowLan = on;
    try {
      await coreSetAllowLan(on);
      await profileStore.refresh();
    } catch (error) {
      allowLan = !on;
      appToast.error(error, { title: FAILED });
    }
  }

  async function setAsk(on: boolean) {
    const existing = local?.connection_ask;
    ask = on;
    try {
      await coreSetConnectionAsk({
        enabled: on,
        timeout_ms: existing?.timeout_ms ?? 60000,
        group_by: existing?.group_by ?? "process",
        remember_default: existing?.remember_default ?? true,
      });
      await profileStore.refresh();
    } catch (error) {
      ask = !on;
      appToast.error(error, { title: FAILED });
    }
  }

  // --- Zeytun's own traffic ---
  type Route = "direct" | "local_proxy";
  const ROUTES: { value: Route; label: string }[] = [
    { value: "direct", label: "Direct" },
    { value: "local_proxy", label: "Through Zeytun" },
  ];
  // Two choices only: the app reaches a server through its own port or not at
  // all, so an older saved policy reads back as "Through Zeytun".
  let routes = $state<Record<TrafficKind, Route>>({
    app_update: "direct",
    subscription: "direct",
    geoip: "direct",
  });
  const TRAFFIC = $derived<{ kind: TrafficKind; title: string; hint?: string }[]>([
    { kind: "app_update", title: "App updates" },
    { kind: "subscription", title: "Subscriptions" },
    {
      kind: "geoip",
      title: "Country database",
      hint: geoipStore.month ? `You have ${monthText(geoipStore.month)}.` : undefined,
    },
  ]);

  async function setRoute(kind: TrafficKind, route: Route) {
    const before = routes[kind];
    if (before === route) return;
    routes[kind] = route;
    try {
      await coreNetworkPolicySet(kind, { kind: route });
    } catch (error) {
      routes[kind] = before;
      appToast.error(error, { title: FAILED });
    }
  }

  // --- TUN helper (macOS) ---
  let helper = $state(false);
  let removing = $state(false);

  async function removeHelper() {
    if (removing) return;
    removing = true;
    try {
      await helperUninstall();
      appToast.success("TUN helper removed", {
        description: "Zeytun is off. TUN installs the helper again.",
      });
    } catch (error) {
      appToast.error(error, { title: "Couldn't remove the TUN helper" });
    } finally {
      helper = await helperInstalled().catch(() => false);
      removing = false;
      await profileStore.refresh().catch((error) => console.error("Profile refresh failed", error));
    }
  }

  onMount(() => {
    void helperInstalled().then((yes) => (helper = yes), () => {});
    void geoipStore.loadMonth();
    coreGetLocalNetworkInfo().then(
      (info) => (ip = info?.localIp || null),
      (error) => console.error("Failed to read this computer's address", error),
    );
    coreNetworkPolicyGet().then(
      (saved) => {
        for (const kind of Object.keys(routes) as TrafficKind[]) {
          routes[kind] = (saved[kind]?.kind ?? "direct") === "direct" ? "direct" : "local_proxy";
        }
      },
      (error) => console.error("Failed to read how Zeytun connects", error),
    );
  });
</script>

<Section title="On this network">
  <Row title="Local port" hint="Apps you set up yourself connect here." problem={portProblem}>
    <Input
      bind:value={port}
      aria-label="Local port"
      aria-invalid={portProblem ? "true" : undefined}
      inputmode="numeric"
      maxlength={5}
      class="{FIELD} w-45 shrink-0 font-mono text-[13px]!"
      oninput={() => (portProblem = null)}
      onblur={() => void savePort()}
      onkeydown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
        if (event.key === "Escape") {
          port = String(powerStore.port);
          portProblem = null;
        }
      }}
    />
  </Row>
  <Row label title="Let other devices use Zeytun" hint={lanHint}>
    <Switch checked={allowLan} onCheckedChange={(on: boolean) => void setAllowLan(on)} />
  </Row>
  <Row label title="Ask about new connections" hint="When no rule matches, choose where it goes.">
    <Switch checked={ask} onCheckedChange={(on: boolean) => void setAsk(on)} />
  </Row>
</Section>

<Section title="Zeytun's own traffic">
  {#each TRAFFIC as { kind, title, hint } (kind)}
    <Row {title} {hint}>
      <Pick
        label={title}
        class="w-45"
        value={routes[kind]}
        options={ROUTES}
        onpick={(route) => void setRoute(kind, route)}
      />
    </Row>
  {/each}
</Section>

{#if helper}
  <Section title="TUN helper">
    <Row
      title="Installed"
      hint="Runs TUN without asking for your password each time. Removing it turns Zeytun off."
    >
      <Button variant="secondary" disabled={removing} onclick={() => void removeHelper()}>
        {#if removing}<Spinner class="size-4" />{/if}
        Remove
      </Button>
    </Row>
  </Section>
{/if}
