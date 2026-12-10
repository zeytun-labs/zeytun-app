<script lang="ts">
  import * as Card from "$lib/components/ui/card";
  import { Switch } from "$lib/components/ui/switch";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner/index.js";
  import * as Tooltip from "$lib/components/ui/tooltip";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { InformationCircleIcon } from "@hugeicons/core-free-icons";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { toast } from "svelte-sonner";
  import { errorMessage } from "$lib/errors";
  import {
    coreSetSystemProxy,
    coreSetInboundMode,
    coreSetAllowLan,
    appIsElevated,
    appRequestElevation,
    helperInstalled,
    helperUninstall,
  } from "$lib/core/api";

  const isSystemProxyOn = $derived(
    profileStore.profile?.local_proxy.system_proxy === true,
  );

  const isTunModeOn = $derived(
    profileStore.profile?.local_proxy.mode === "tun",
  );

  // macOS: the helper that runs the core as root. TUN installs it on first
  // use; refreshed after each TUN toggle since that may have installed it.
  let isHelperInstalled = $state(false);
  let removingHelper = $state(false);

  async function refreshHelper() {
    try {
      isHelperInstalled = await helperInstalled();
    } catch {
      isHelperInstalled = false;
    }
  }

  $effect(() => {
    void isTunModeOn;
    refreshHelper();
  });

  async function removeHelper() {
    if (removingHelper) return;
    removingHelper = true;
    try {
      await helperUninstall();
      toast.success("Zeytun helper removed", {
        description: "The core is stopped. TUN Mode installs the helper again.",
      });
    } catch (e) {
      console.error("Failed to remove helper:", e);
      toast.error("Failed to remove the Zeytun helper", {
        description: errorMessage(e),
      });
    } finally {
      removingHelper = false;
      await refreshHelper();
      await profileStore.refresh();
    }
  }

  const isLanAllowed = $derived(
    profileStore.profile?.local_proxy.listen === "0.0.0.0",
  );

  async function toggleSystemProxy(checked: boolean) {
    try {
      await profileStore.toggleNetwork("systemProxy", () =>
        coreSetSystemProxy(checked),
      );
    } catch (e) {
      console.error("Failed to toggle system proxy:", e);
      toast.error("Failed to toggle System Proxy", {
        description: errorMessage(e),
      });
    }
  }

  async function toggleTunMode(checked: boolean) {
    try {
      if (checked) {
        const elevated = await appIsElevated();
        if (!elevated) {
          try {
            await appRequestElevation();
            return;
          } catch (elevErr) {
            console.warn("Elevation request cancelled or failed:", elevErr);
            toast.error("Administrator privileges required for TUN mode", {
              description: errorMessage(elevErr),
            });
            return;
          }
        }
      }
      await profileStore.toggleNetwork("tun", () =>
        coreSetInboundMode(checked ? "tun" : "mixed"),
      );
    } catch (e) {
      console.error("Failed to toggle tun mode:", e);
      toast.error("Failed to toggle TUN Mode", {
        description: errorMessage(e),
      });
    }
  }

  async function toggleLanAccess(checked: boolean) {
    try {
      if (checked) {
        const elevated = await appIsElevated();
        if (!elevated) {
          try {
            await appRequestElevation();
            return;
          } catch (elevErr) {
            console.warn("Elevation request cancelled or failed:", elevErr);
            toast.error(
              "Administrator privileges required for HTTP/SOCKS LAN proxy",
              {
                description: errorMessage(elevErr),
              },
            );
            return;
          }
        }
      }
      await coreSetAllowLan(checked);
      // Set pending restart flag instead of auto-refreshing
      profileStore.pendingRestart = true;
    } catch (e) {
      console.error("Failed to toggle LAN access:", e);
      toast.error("Failed to toggle LAN access", {
        description: errorMessage(e),
      });
    }
  }
</script>

<div
  class="mx-auto w-full flex-1 gap-4 grid grid-cols-[auto_auto] min-h-0 min-w-0"
>
  <Card.Root class="bg-card/70 border-border/40 py-4 rounded-3xl">
    <Card.Header class="flex flex-row items-center justify-between">
      <div class="flex items-center gap-2">
        <Card.Title class="text-base font-semibold">System Proxy</Card.Title>
        <Tooltip.Provider>
          <Tooltip.Root>
            <Tooltip.Trigger>
              <HugeiconsIcon
                icon={InformationCircleIcon}
                class="size-4 text-muted-foreground hover:text-foreground transition-colors"
              />
            </Tooltip.Trigger>
            <Tooltip.Content side="bottom">
              <p class="max-w-xs">
                Handles traffic for applications that respect system proxy
                settings. It provides excellent compatibility and performance
                for most standard apps.
              </p>
            </Tooltip.Content>
          </Tooltip.Root>
        </Tooltip.Provider>
      </div>
      {#if profileStore.networkToggle === "systemProxy"}
        <Spinner aria-label="Changing System Proxy" />
      {/if}
      <Switch
        checked={isSystemProxyOn}
        onCheckedChange={toggleSystemProxy}
        disabled={profileStore.loading || profileStore.networkToggle !== null}
      />
    </Card.Header>
  </Card.Root>

  <Card.Root class="bg-card/70 border-border/40 py-4 rounded-3xl">
    <Card.Header class="flex flex-row items-center justify-between">
      <div class="flex items-center gap-2">
        <Card.Title class="text-base font-semibold">Tun Mode</Card.Title>
        <Tooltip.Provider>
          <Tooltip.Root>
            <Tooltip.Trigger>
              <HugeiconsIcon
                icon={InformationCircleIcon}
                class="size-4 text-muted-foreground hover:text-foreground transition-colors"
              />
            </Tooltip.Trigger>
            <Tooltip.Content side="bottom">
              <p class="max-w-xs">
                Captures traffic from apps that ignore system proxies by routing
                everything through a virtual interface. We highly recommend
                keeping this enabled and using Rules to precisely control which
                apps or domains go through the proxy.
              </p>
            </Tooltip.Content>
          </Tooltip.Root>
        </Tooltip.Provider>
      </div>
      {#if profileStore.networkToggle === "tun"}
        <Spinner aria-label="Changing TUN Mode" />
      {/if}
      <Switch
        checked={isTunModeOn}
        onCheckedChange={toggleTunMode}
        disabled={profileStore.loading || profileStore.networkToggle !== null}
      />
    </Card.Header>
  </Card.Root>

  <Card.Root class="bg-card/70 border-border/40 py-4 rounded-3xl">
    <Card.Header class="flex flex-row items-center justify-between">
      <div class="flex items-center gap-2">
        <Card.Title class="text-base font-semibold"
          >HTTP & SOCKS5 Proxy</Card.Title
        >
        <Tooltip.Provider>
          <Tooltip.Root>
            <Tooltip.Trigger>
              <HugeiconsIcon
                icon={InformationCircleIcon}
                class="size-4 text-muted-foreground hover:text-foreground transition-colors"
              />
            </Tooltip.Trigger>
            <Tooltip.Content side="bottom">
              <p class="max-w-xs">
                Allows Zeytun to function as a standard HTTP and SOCKS5 proxy
                server for other devices connected to your Local Area Network
                (LAN).
              </p>
            </Tooltip.Content>
          </Tooltip.Root>
        </Tooltip.Provider>
      </div>
      <Switch
        checked={isLanAllowed}
        onCheckedChange={toggleLanAccess}
        disabled={profileStore.loading}
      />
    </Card.Header>
  </Card.Root>

  {#if isHelperInstalled}
    <Card.Root class="bg-card/70 border-border/40 py-4 rounded-3xl">
      <Card.Header class="flex flex-row items-center justify-between">
        <div class="flex items-center gap-2">
          <Card.Title class="text-base font-semibold">Zeytun Helper</Card.Title>
          <Tooltip.Provider>
            <Tooltip.Root>
              <Tooltip.Trigger>
                <HugeiconsIcon
                  icon={InformationCircleIcon}
                  class="size-4 text-muted-foreground hover:text-foreground transition-colors"
                />
              </Tooltip.Trigger>
              <Tooltip.Content side="bottom">
                <p class="max-w-xs">
                  A small background service that runs the core with the
                  privileges TUN Mode needs, so Zeytun only asks for your
                  password once. It checks every configuration before running
                  it. Removing it stops the core.
                </p>
              </Tooltip.Content>
            </Tooltip.Root>
          </Tooltip.Provider>
        </div>
        <Button
          variant="outline"
          size="sm"
          class="rounded-full"
          onclick={removeHelper}
          disabled={removingHelper || profileStore.networkToggle !== null}
        >
          {#if removingHelper}<Spinner aria-label="Removing helper" />{/if}
          Remove
        </Button>
      </Card.Header>
    </Card.Root>
  {/if}
</div>
