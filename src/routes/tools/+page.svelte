<script lang="ts">
  import CallsCard from "$lib/components/tools/calls-card.svelte";
  import QualityCard from "$lib/components/tools/quality-card.svelte";
</script>

<div class="flex h-full min-h-0 gap-3" data-tauri-drag-region>
  <QualityCard />
  <CallsCard />
</div>
