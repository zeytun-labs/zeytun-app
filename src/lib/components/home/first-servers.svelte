<script lang="ts">
  import { slidingRows } from "$lib/actions/sliding-highlight";
  import { goto } from "$app/navigation";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowDown02Icon, ArrowRight02Icon, Link04Icon, PencilEdit02Icon } from "@hugeicons/core-free-icons";
  import { profileDialogs } from "$lib/components/profile/dialogs.svelte";
  import { addPasted } from "$lib/components/servers/add";
  import { serversView } from "$lib/components/servers/view.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Spinner } from "$lib/components/ui/spinner";
  import { countOf, readPasted } from "$lib/core/server-view";
  import { profileStore } from "$lib/stores/profile.svelte";
  import { subscriptionsStore } from "$lib/stores/subscriptions.svelte";
  import { appToast } from "$lib/toast";
  import HomeCard from "./home-card.svelte";

  let text = $state("");
  let adding = $state(false);
  const read = $derived(readPasted(text));
  const unknown = $derived(read.items.length === 0 && read.unknown > 0);

  async function add(event: SubmitEvent) {
    event.preventDefault();
    if (adding || read.items.length === 0) return;
    adding = true;
    try {
      const { subscriptions, servers, failed, problem } = await addPasted(read.items);
      if (failed > 0) appToast.error(problem, { title: "Couldn't add it" });
      for (const id of subscriptions) {
        const source = subscriptionsStore.sources.find((item) => item.id === id);
        // Says itself what went wrong.
        if (source) await serversView.updateSubscription(source);
      }
      if (servers.length + subscriptions.length === 0) return;
      const total = profileStore.proxies.length;
      if (total === 0) {
        // The link was saved but brought nothing: its page has the reason.
        serversView.open("subscriptions", { kind: "subscription", id: subscriptions[0] });
        void goto("/policy?tab=subscriptions");
        return;
      }
      appToast.success(`${countOf(total, "server")} added`, {
        description:
          profileStore.outboundMode === "direct"
            ? "Zeytun is set to Direct. Pick By rules or All traffic to use what you added."
            : "You can turn Zeytun on now.",
      });
    } finally {
      adding = false;
    }
  }
</script>

{#snippet way(icon: typeof PencilEdit02Icon, title: string, hint: string)}
  <span class="bg-muted flex size-8 shrink-0 items-center justify-center rounded-xl">
    <HugeiconsIcon {icon} class="text-muted-foreground size-4.5" />
  </span>
  <span class="min-w-0 flex-1">
    <span class="block text-[13px] font-medium">{title}</span>
    <span class="text-muted-foreground block text-xs">{hint}</span>
  </span>
  <HugeiconsIcon icon={ArrowRight02Icon} class="text-muted-foreground size-4 shrink-0" />
{/snippet}

<HomeCard label="Add your servers" class="flex-1 justify-center overflow-y-auto p-10">
  <h2 class="text-[28px] leading-9 font-semibold tracking-tight">Add your servers</h2>
  <p class="text-muted-foreground mt-2 text-[13px]">
    Paste the link your provider gave you. It can be a subscription or a single server.
  </p>
  <form class="mt-5 flex gap-2.5" onsubmit={add}>
    <div class="relative min-w-0 flex-1">
      <HugeiconsIcon
        icon={Link04Icon}
        class="text-muted-foreground pointer-events-none absolute start-4 top-1/2 size-4.5 -translate-y-1/2"
      />
      <!-- svelte-ignore a11y_autofocus -->
      <Input
        bind:value={text}
        autofocus
        spellcheck={false}
        disabled={adding}
        aria-label="Link"
        aria-invalid={unknown || undefined}
        placeholder="Paste a link"
        class="bg-background border-border h-11 rounded-full ps-11 pe-4 text-[13px]!"
      />
    </div>
    <Button type="submit" class="h-11 min-w-18 rounded-full px-5" disabled={adding || read.items.length === 0}>
      {#if adding}<Spinner class="size-4" />{/if}
      {adding ? "Adding" : "Add"}
    </Button>
  </form>
  {#if unknown}
    <p class="text-destructive mt-2 px-1 text-xs" role="status">This is not a link Zeytun knows.</p>
  {/if}
  <div use:slidingRows class="bg-background mt-5 rounded-[20px] p-1">
    <button
      type="button"
      data-item
      onclick={() => profileDialogs.show({ kind: "import" })}
      class="focus-visible:ring-ring flex h-15 w-full items-center gap-3 rounded-2xl px-3 text-start outline-none focus-visible:ring-2 focus-visible:ring-inset"
    >
      {@render way(ArrowDown02Icon, "Import a profile", "A .zeytun.json file from another computer")}
    </button>
    <a
      data-item
      href="/policy?add=hand"
      class="focus-visible:ring-ring flex h-15 w-full items-center gap-3 rounded-2xl px-3 outline-none focus-visible:ring-2 focus-visible:ring-inset"
    >
      {@render way(PencilEdit02Icon, "Enter a server by hand", "Address, port and password")}
    </a>
  </div>
</HomeCard>
