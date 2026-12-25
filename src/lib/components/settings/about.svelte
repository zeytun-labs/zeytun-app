<script lang="ts">
  import { onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import {
    Alert02Icon,
    ArrowRight02Icon,
    Copy01Icon,
    Link01Icon,
    RefreshIcon,
    Route01Icon,
    Tick02Icon,
  } from "@hugeicons/core-free-icons";
  import LogoIcon from "$lib/components/logo-icon.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Spinner } from "$lib/components/ui/spinner";
  import { monthText, versionText } from "$lib/about";
  import { appDetails, type AppDetails } from "$lib/core/api";
  import { updaterStore } from "$lib/stores/updater.svelte";
  import { appToast } from "$lib/toast";

  const REPO = "https://github.com/zeytun-labs/zeytun-app";
  const LINKS = [
    {
      title: "Report a problem",
      hint: "Opens GitHub. You choose whether to attach logs.",
      icon: Alert02Icon,
      url: `${REPO}/issues/new/choose`,
    },
    { title: "What's new", hint: "Changes in every version", icon: Route01Icon, url: `${REPO}/releases` },
    { title: "Source code", hint: "Zeytun is open source", icon: Link01Icon, url: REPO },
  ];

  let version = $state("");
  let details = $state<AppDetails | null>(null);
  let copied = $state(false);

  const checking = $derived(updaterStore.phase === "checking");
  const updateText = $derived.by(() => {
    if (updaterStore.update) {
      const next = versionText(updaterStore.update.version);
      return updaterStore.ready ? `, ${next} is ready` : `, ${next} is available`;
    }
    return updaterStore.upToDate ? ", up to date" : "";
  });
  const versions = $derived(
    [
      { name: "Zeytun", value: version && versionText(version) },
      { name: "Zeytun core", value: details?.core_version && versionText(details.core_version) },
      { name: "Country database", value: details?.country_month && monthText(details.country_month) },
      { name: "System", value: details?.system },
    ].filter((row) => row.value),
  );

  onMount(() => {
    const failed = (error: unknown) => console.error("Failed to read the versions", error);
    getVersion().then((value) => (version = value ?? ""), failed);
    appDetails().then((value) => (details = value), failed);
  });

  async function open(url: string) {
    try {
      await openUrl(url);
    } catch (error) {
      appToast.error(error, { title: "Couldn't open the page" });
    }
  }

  async function copyDetails() {
    try {
      await writeText(versions.map((row) => `${row.name}: ${row.value}`).join("\n"));
      copied = true;
      setTimeout(() => (copied = false), 1600);
    } catch (error) {
      appToast.error(error, { title: "Couldn't copy the details" });
    }
  }
</script>

<div class="flex flex-col items-center pt-3 text-center">
  <LogoIcon class="text-primary size-18" />
  <h2 class="mt-3 text-[28px] leading-9 font-semibold tracking-tight">Zeytun</h2>
  {#if version}
    <p class="text-muted-foreground text-[13px]">Version {versionText(version)}{updateText}</p>
  {/if}
  <div class="mt-3.5 flex gap-2.5">
    {#if updaterStore.available}
      <Button href="/settings?tab=updates" data-sveltekit-replacestate>See the update</Button>
    {:else}
      <Button variant="secondary" disabled={checking} onclick={() => void updaterStore.check()}>
        {#if checking}<Spinner class="size-4" />{:else}<HugeiconsIcon icon={RefreshIcon} />{/if}
        {checking ? "Checking" : "Check for updates"}
      </Button>
    {/if}
    <Button variant="secondary" disabled={versions.length === 0} onclick={() => void copyDetails()}>
      {#if copied}<HugeiconsIcon icon={Tick02Icon} />{:else}<HugeiconsIcon icon={Copy01Icon} />{/if}
      {copied ? "Copied" : "Copy details"}
    </Button>
  </div>
</div>

<div class="bg-background border-border rounded-[20px] border p-1">
  {#each LINKS as link (link.url)}
    <button
      type="button"
      onclick={() => void open(link.url)}
      class="hover:bg-foreground/5 focus-visible:ring-ring flex w-full items-center gap-3 rounded-2xl px-3 py-2.5 text-start outline-none focus-visible:ring-2"
    >
      <span class="bg-muted text-muted-foreground flex size-8 shrink-0 items-center justify-center rounded-[10px]">
        <HugeiconsIcon icon={link.icon} class="size-4.5" />
      </span>
      <span class="min-w-0 flex-1">
        <span class="block text-[13px] font-medium">{link.title}</span>
        <span class="text-muted-foreground block text-xs">{link.hint}</span>
      </span>
      <HugeiconsIcon icon={ArrowRight02Icon} class="text-muted-foreground size-4 rtl:rotate-180" />
    </button>
  {/each}
</div>

<section class="text-[13px]">
  <h3 class="font-medium">Versions</h3>
  <dl class="mt-2 flex flex-col gap-2">
    {#each versions as row (row.name)}
      <div class="flex justify-between gap-4">
        <dt class="text-muted-foreground">{row.name}</dt>
        <dd class="font-medium select-text">{row.value}</dd>
      </div>
    {/each}
  </dl>
</section>

<!-- The database's license asks for this line and link. -->
<p class="text-muted-foreground mt-auto text-xs">
  Country data by
  <button
    type="button"
    class="hover:text-foreground focus-visible:ring-ring rounded underline underline-offset-2 outline-none focus-visible:ring-2"
    onclick={() => void open("https://db-ip.com")}>DB-IP</button
  >, used under CC BY 4.0.
</p>
