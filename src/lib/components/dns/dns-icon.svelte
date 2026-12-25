<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import type { GlobeIcon } from "@hugeicons/core-free-icons";

  let { icon, size = "small" }: { icon: typeof GlobeIcon; size?: "small" | "row" | "large" } = $props();
  const LOOKS = {
    small: ["size-6 rounded-lg", "size-3.5"],
    row: ["size-9 rounded-xl", "size-4.5"],
    large: ["size-10 rounded-xl", "size-5.5"],
  };
</script>

<span aria-hidden="true" class="bg-muted flex shrink-0 items-center justify-center {LOOKS[size][0]}">
  <HugeiconsIcon {icon} class="text-muted-foreground {LOOKS[size][1]}" />
</span>
