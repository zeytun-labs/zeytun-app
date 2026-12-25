<script lang="ts">
  import { whereOf } from "$lib/core/rules";

  let { to }: { to: string } = $props();

  const COLORS = { server: "bg-chart-1", direct: "bg-chart-2", block: "bg-destructive" };
</script>

<span aria-hidden="true" class="size-2 shrink-0 rounded-full {COLORS[whereOf(to)]}"></span>
