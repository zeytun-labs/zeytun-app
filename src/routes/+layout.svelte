<script lang="ts">
  import AppSidebar from "$lib/components/app-sidebar.svelte";
  import { themePreference } from "$lib/theme.svelte.js";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { Button } from "$lib/components/ui/button";
  import { onMount, untrack } from "svelte";
  import { fly } from "svelte/transition";
  import { prefersReducedMotion } from "svelte/motion";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import * as Tooltip from "$lib/components/ui/tooltip/index.js";
  import {
    coreSyncConnectionAskWindow,
    crashDumpListUnseen,
    crashDumpRead,
    crashDumpDismiss,
  } from "$lib/core/api";
  import { toast } from "svelte-sonner";
  import CopyMark from "$lib/components/copy-mark.svelte";
  import { useCopied } from "$lib/composables/use-copied.svelte";
  import { errorWithCopy } from "$lib/toast";
  import { shouldTurnOn } from "$lib/power";
  import { powerStore } from "$lib/stores/power.svelte";
  import { installControlSounds, installToastSounds } from "$lib/sounds";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { logsStore } from "$lib/stores/logs.svelte";
  import { notificationStore, SCOPE_SYSTEM } from "$lib/stores/notifications.svelte";
  import { updaterStore } from "$lib/stores/updater.svelte";
  import { geoipStore } from "$lib/stores/geoip.svelte";
  import { page } from "$app/state";
  import { goto, onNavigate } from "$app/navigation";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { Spinner } from "$lib/components/ui/spinner";

  import "./layout.css";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    Alert01Icon,
    RefreshIcon,
    Settings02Icon,
  } from "@hugeicons/core-free-icons";
  import LogoLoader from "$lib/components/logo-loader.svelte";

  import TunPermission from "$lib/components/permission/tun-permission.svelte";
  import ProfileDialogs from "$lib/components/profile/profile-dialogs.svelte";
  import CriticalBanner from "$lib/components/critical-banner.svelte";
  import { Toaster } from "$lib/components/ui/sonner/index.js";
  import { initFlagPolyfill } from "$lib/utils/flags";
  import { installErrorLogging } from "$lib/log";
  import { announceWrapped } from "$lib/components/usage/reports/announce";
  import { usageView } from "$lib/components/usage/view.svelte";

  initFlagPolyfill();

  const { children } = $props();

  // The popup windows have their own self-contained layout — skip the
  // dashboard shell AND the core startup sequence for them. Inspector is a
  // regular route inside the main window.
  const bare = $derived(/^\/(connection-ask|night-report)/.test(page.url.pathname));

  $effect(() => {
    if (typeof document === "undefined") return;
    document.documentElement.classList.toggle(
      "popup",
      bare,
    );
  });

  // The old page leaves first, then the new one comes in. Not a view
  // transition: WebKit drops the pointer while one runs, so the open
  // navigation closed under the mouse, and its picture lay below the page.
  let main = $state<HTMLElement | null>(null);
  onNavigate(async (navigation) => {
    if (bare || !main || document.hidden || prefersReducedMotion.current) return;
    if (navigation.from?.url.pathname === navigation.to?.url.pathname) return;
    const leaving = main.animate(
      { opacity: 0, transform: "scale(0.992)" },
      { duration: 90, easing: "ease-in", fill: "forwards" },
    );
    await leaving.finished.catch(() => {});
  });

  let isAppInitializing = $state(true);
  let startupError = $state<string | null>(null);
  let startupProgress = $state(0);
  const startupCopy = useCopied(2000);

  async function runStartupSequence() {
    startupError = null;
    startupProgress = 15;
    try {
      // Load saved settings and profile registry first (local SQLite, independent of core).
      await settingsStore.init();
      startupProgress = 40;

      await profileStore.load();
      startupProgress = 65;

      startupProgress = 100;

      // Brief gentle transition to let 100% register before unmounting
      await new Promise((r) => setTimeout(r, 150));

      isAppInitializing = false;
      void checkCrashDumps();
      // Turn on in the background: Home shows the progress, and a failure there
      // comes with a way to fix it instead of a dead end.
      // Without servers there is nothing to turn on, and Home says how to begin.
      if (shouldTurnOn(settingsStore.settings) && !profileStore.hasNoServers) {
        await powerStore.start({ quiet: true });
      }
      // Updater needs the profile and never blocks startup.
      updaterStore.startAuto();
      void announceWrapped();
      // GeoIP refresh is fire-and-forget (a slow CDN must never block startup).
      if (settingsStore.settings.autoUpdateGeoIp) {
        void geoipStore.autoUpdate();
      }
    } catch (err) {
      console.error("Startup failed:", err);
      startupError = errorMessage(err);
      try {
        await settingsStore.init();
        await profileStore.load();
      } catch {
        // ignore fallback failure
      }
    }
  }

  async function checkCrashDumps() {
    try {
      const dumps = await crashDumpListUnseen();
      if (!dumps || dumps.length === 0) return;

      const latest = dumps[0];
      const content = await crashDumpRead(latest).catch(() => null);

      // Mark seen immediately so the alert shows once per crash, not on every restart
      void crashDumpDismiss();

      const reports = dumps.length > 1 ? `${dumps.length} reports were saved.` : "A report was saved.";
      notificationStore.pushNotification({
        title: "Zeytun closed unexpectedly last time",
        message: reports,
        severity: 1,
        scope: SCOPE_SYSTEM,
        code: "CRASH_DUMP",
        attrs: { path: latest },
      });

      const crashToast = { description: reports, duration: 15000 };
      if (content) errorWithCopy("Zeytun closed unexpectedly last time", crashToast, content, "Copy report");
      else toast.error("Zeytun closed unexpectedly last time", crashToast);
    } catch (err) {
      console.error("Failed to check crash dumps:", err);
    }
  }

  // Tauri command rejections arrive as the serialized CommandError
  // (`{ kind, message }`), not an Error instance — unwrap it for display.
  function errorMessage(err: unknown): string {
    if (typeof err === "string") return err;
    if (err && typeof err === "object" && "message" in err) {
      const m = (err as { message: unknown }).message;
      if (typeof m === "string") return m;
    }
    if (err instanceof Error) return err.message;
    return "Unknown startup error";
  }

  // The connection-ask popup is a whole WebView, so it only exists while the
  // active profile has Connection Ask on. The main window owns this: its
  // profile store sees every path that changes the setting (toggle, profile
  // switch, import).
  // Booleans, so the effect re-runs only when the setting actually flips,
  // not on every profile refresh.
  const profileLoaded = $derived(profileStore.profile !== null);
  const connectionAskEnabled = $derived(
    profileStore.profile?.local_proxy?.connection_ask?.enabled ?? false,
  );
  $effect(() => {
    // Requests never depend on this: Rust queues them and creates the window
    // on demand. Creating it early just makes the first popup instant.
    if (bare || !profileLoaded) return;
    void coreSyncConnectionAskWindow(connectionAskEnabled).catch((err) =>
      console.error("Failed to sync the connection-ask window:", err),
    );
  });

  onMount(() => {
    installErrorLogging();
    // Tauri opens index.html by default; SvelteKit's Home route is /.
    if (window.location.pathname === "/index.html") {
      void goto("/", { replaceState: true });
    }
    themePreference.init();
    settingsStore.init();
    // Register backend sync listeners before the core boots so we don't miss the
    // daemon's first status transition.
    void profileStore.startListening();
    // Start listening to Core logs and retaining them in the background
    void logsStore.init();
    void notificationStore.init();

    // If bare (e.g. connection-ask), just keep listening but do NOT run core startup.
    if (bare) {
      return () => {
        profileStore.stopListening();
        logsStore.stopListening();
        notificationStore.stopListening();
      };
    }

    const removeControlSounds = installControlSounds();
    const removeToastSounds = installToastSounds();

    // The tray only asks. Turning on happens here, where a permission question
    // or a problem can be shown.
    let unlistenPower: UnlistenFn | undefined;
    void listen("tray-power", async () => {
      if (isAppInitializing) return;
      const nothingToTurnOn = powerStore.phase === "off" && profileStore.hasNoServers;
      if (!nothingToTurnOn) {
        await powerStore.toggle();
        if (!powerStore.askingPermission && !powerStore.error) return;
      }
      await getCurrentWindow().show();
      await getCurrentWindow().setFocus();
      void goto("/");
    }).then((fn) => (unlistenPower = fn));
    let unlistenOpen: UnlistenFn | undefined;
    void listen<string>("tray-open", ({ payload }) => void goto(payload)).then((fn) => (unlistenOpen = fn));

    // "See the report" in the Good morning message.
    let unlistenNight: UnlistenFn | undefined;
    void listen<number>("open-night-report", ({ payload }) => {
      usageView.openReport({ kind: "night", id: payload });
      void goto("/usage");
    }).then((fn) => (unlistenNight = fn));

    let unlistenWake: UnlistenFn | undefined;
    void listen("system-wake", async () => {
      try {
        await profileStore.refresh();
        void updaterStore.check(true);
        void announceWrapped();
      } catch (err) {
        console.error("Failed to refresh on system wake:", err);
      }
    }).then((fn) => (unlistenWake = fn));

    const handleVisibilityChange = () => {
      if (document.visibilityState === "visible") {
        void profileStore.refresh();
      }
    };
    document.addEventListener("visibilitychange", handleVisibilityChange);

    // The loading UI is now rendered — reveal the window (kills the white flash)
    // and kick off the core startup. show() is fire-and-forget.
    void getCurrentWindow().show();
    void runStartupSequence();

    return () => {
      profileStore.stopListening();
      logsStore.stopListening();
      notificationStore.stopListening();
      removeControlSounds();
      removeToastSounds();
      unlistenPower?.();
      unlistenOpen?.();
      unlistenWake?.();
      unlistenNight?.();
      document.removeEventListener("visibilitychange", handleVisibilityChange);
    };
  });

  // Find out when the core goes away on its own, and when it came up.
  $effect(() => {
    const status = profileStore.coreStatus;
    if (bare || isAppInitializing) return;
    untrack(() => void powerStore.onCoreStatus(status));
  });

</script>

{#if bare}
  {@render children()}
{:else}
  {#if isAppInitializing}
    <div
      class="bg-background text-foreground relative flex h-screen flex-col items-center justify-center p-6 select-none"
      data-tauri-drag-region
    >
      {#if startupError}
        <div
          class="bg-card/75 border-border/80 shadow-2xl relative flex w-full max-w-md flex-col items-center gap-5 rounded-2xl border p-6 text-center backdrop-blur-xl animate-in fade-in zoom-in-95 duration-200"
        >
          <div
            class="bg-destructive/10 text-destructive flex size-12 items-center justify-center rounded-full"
          >
            <HugeiconsIcon icon={Alert01Icon} class="size-6" />
          </div>

          <div class="flex flex-col gap-1.5">
            <h1 class="text-base font-semibold text-foreground">Zeytun could not load</h1>
            <p class="text-muted-foreground text-xs leading-relaxed max-w-sm">
              Your settings or profile could not be read. Try again, or open the app without them.
            </p>
          </div>

          <div class="w-full overflow-hidden rounded-xl border border-border/60 bg-muted/40 text-left">
            <div class="flex items-center justify-between border-b border-border/40 px-3 py-1.5 bg-muted/20">
              <span class="text-[11px] font-mono font-medium text-muted-foreground">Error Details</span>
              <Button
                variant="ghost"
                size="sm"
                class="h-6 gap-1 px-2 text-[11px] text-muted-foreground hover:text-foreground"
                onclick={() => startupError && void startupCopy.copy(startupError, "Couldn't copy the error")}
              >
                <CopyMark copied={startupCopy.copied} iconClass="size-3" />
              </Button>
            </div>
            <pre class="max-h-28 overflow-y-auto p-3 font-mono text-xs text-foreground/80 whitespace-pre-wrap break-all select-text">{startupError}</pre>
          </div>

          <div class="flex w-full flex-col gap-2 pt-1">
            <div class="flex w-full gap-2">
              <Button
                class="flex-1 gap-2"
                onclick={() => void runStartupSequence()}
              >
                <HugeiconsIcon icon={RefreshIcon} class="size-4" />
                <span>Retry</span>
              </Button>

              <Button
                variant="outline"
                class="gap-2"
                onclick={() => {
                  isAppInitializing = false;
                  void goto("/settings");
                }}
              >
                <HugeiconsIcon icon={Settings02Icon} class="size-4" />
                <span>Settings</span>
              </Button>
            </div>

            <Button
              variant="ghost"
              class="w-full text-xs text-muted-foreground hover:text-foreground h-8"
              onclick={() => { isAppInitializing = false; }}
            >
              Open anyway
            </Button>
          </div>
        </div>
      {:else}
        <div class="flex flex-col items-center gap-5 animate-in fade-in duration-300">
          <LogoLoader size={64} variant="shimmer" />
          <div class="w-16 h-[5px] rounded-full bg-border/60 overflow-hidden relative">
            <div
              class="h-full bg-primary rounded-full transition-all duration-300 ease-out shadow-[0_0_8px_var(--color-primary)]"
              style="width: {startupProgress}%;"
            ></div>
          </div>
        </div>
      {/if}
    </div>
  {:else}
    <Tooltip.Provider>
      <div
        class="relative flex h-screen flex-row overflow-hidden"
        data-tauri-drag-region
      >
        <div class="w-24">
          <AppSidebar />
        </div>
        <!-- pl leaves room for fixed icon rail (w-14 + start-3 gutter) -->
        <div
          class="relative flex min-h-0 min-w-0 flex-1 flex-col"
          data-tauri-drag-region
        >
          <CriticalBanner />
          <div class="relative flex min-h-0 flex-1 flex-col pr-2">
            <!-- keying on the pathname remounts the page on route change, so
                 every page starts fresh -->
            {#key page.url.pathname}
              <main
                bind:this={main}
                in:fly={{ y: 14, duration: prefersReducedMotion.current ? 0 : 300 }}
                class="min-h-0 flex-1 py-5 pr-4 pl-2"
                data-tauri-drag-region
              >
                {@render children()}
              </main>
            {/key}
          </div>
        </div>
      </div>
      <ProfileDialogs />
      <TunPermission />
    </Tooltip.Provider>

    {#if profileStore.switching}
      <div
        class="bg-background/60 backdrop-blur-sm fixed inset-0 z-50 flex items-center justify-center transition-opacity animate-in fade-in duration-150"
        data-tauri-drag-region
      >
        <div
          class="bg-card/90 border-border/80 shadow-2xl flex items-center gap-3 rounded-2xl border px-5 py-3 text-foreground"
        >
          <Spinner class="size-4 text-primary" />
          <span class="text-xs font-medium">Switching profile…</span>
        </div>
      </div>
    {/if}
  {/if}

  <Toaster
    position="bottom-right"
    theme={themePreference.value === "system"
      ? "system"
      : themePreference.value}
  />
{/if}
