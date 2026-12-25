<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { EthernetPortIcon, GlobeIcon } from "@hugeicons/core-free-icons";
  import { parseAddress } from "$lib/core/rules";

  let { site }: { site: string } = $props();
</script>

<span aria-hidden="true" class="bg-muted flex size-6 shrink-0 items-center justify-center rounded-lg">
  <HugeiconsIcon icon={parseAddress(site) ? EthernetPortIcon : GlobeIcon} class="text-muted-foreground size-3.5" />
</span>
