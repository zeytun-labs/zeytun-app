<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Alert02Icon } from "@hugeicons/core-free-icons";
  import { page } from "$app/state";
  import { Button } from "$lib/components/ui/button";
  import { noticeOf } from "$lib/core/notices";
  import { notificationStore } from "$lib/stores/notifications.svelte";
  import { powerStore } from "$lib/stores/power.svelte";

  const item = $derived(notificationStore.stickyCritical[0]);
  const notice = $derived(
    item && noticeOf(item, { subscription: () => undefined, set: () => undefined }),
  );
  const canTurnOn = $derived(notice?.action?.does === "turn-on" && powerStore.phase === "off");
  // Home says the same thing itself, with more room.
  const shown = $derived(
    notice && !(page.url.pathname === "/" && (powerStore.error || powerStore.stoppedByItselfAt)),
  );

  async function turnOn() {
    await powerStore.start();
    if (powerStore.isOn) notificationStore.dismissAllCritical();
  }
</script>

{#if shown && notice}
  <div class="shrink-0 pt-5 pr-6 pl-2">
    <div role="alert" class="bg-destructive-tint flex items-center gap-3 rounded-[20px] py-3 ps-4 pe-3">
      <HugeiconsIcon icon={Alert02Icon} class="text-destructive size-5 shrink-0" />
      <div class="min-w-0 flex-1">
        <div class="text-[13px] font-medium">{notice.title}</div>
        <div class="text-muted-foreground truncate text-xs select-text" title={notice.text}>{notice.text}</div>
      </div>
      {#if canTurnOn}
        <Button size="sm" onclick={() => void turnOn()}>Turn on again</Button>
      {/if}
      <Button size="sm" variant="secondary" onclick={() => notificationStore.dismissAllCritical()}>Dismiss</Button>
    </div>
  </div>
{/if}
