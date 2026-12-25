<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { ArrowDown01Icon, Calendar03Icon } from "@hugeicons/core-free-icons";
  import * as DropdownMenu from "$lib/components/ui/dropdown-menu";
  import { monthKey, monthLabel, monthOf, monthsSince, sameMonth } from "$lib/core/usage-month";
  import { usageView as view } from "./view.svelte";

  const now = $derived(view.data?.at ?? new Date());
  const current = $derived(view.month ?? monthOf(now));
  const months = $derived(monthsSince(view.data?.detail.first_ts ?? null, now));

  function pick(key: string) {
    const month = months.find((item) => monthKey(item) === key);
    if (month) view.month = sameMonth(month, monthOf(new Date())) ? null : month;
  }
</script>

<DropdownMenu.Root>
  <DropdownMenu.Trigger
    aria-label="Month: {monthLabel(current, now)}"
    class="bg-background border-border focus-visible:ring-ring flex h-9.5 shrink-0 items-center gap-2.5 rounded-full border px-3.5 text-[13px] font-medium outline-none focus-visible:ring-2"
  >
    <HugeiconsIcon icon={Calendar03Icon} class="text-muted-foreground size-4" />
    {monthLabel(current, now)}
    <HugeiconsIcon icon={ArrowDown01Icon} class="text-muted-foreground size-4" />
  </DropdownMenu.Trigger>
  <DropdownMenu.Content
    align="end"
    class="max-h-[min(20rem,var(--bits-dropdown-menu-content-available-height,20rem))] w-44 min-w-44 overscroll-contain"
  >
    <DropdownMenu.RadioGroup value={monthKey(current)} onValueChange={pick}>
      {#each months as month (monthKey(month))}
        <DropdownMenu.RadioItem value={monthKey(month)}>{monthLabel(month, now)}</DropdownMenu.RadioItem>
      {/each}
    </DropdownMenu.RadioGroup>
  </DropdownMenu.Content>
</DropdownMenu.Root>
