<script lang="ts">
  import type { Snippet } from "svelte";
  import * as Dialog from "$lib/components/ui/dialog";

  let {
    title,
    hint,
    children,
    footer,
  }: { title: string; hint: string; children: Snippet; footer: Snippet } = $props();
</script>

<header class="shrink-0 px-6 pt-6 pe-14">
  <Dialog.Title class="truncate text-xl leading-7 font-semibold tracking-tight" title={title}>{title}</Dialog.Title>
  <Dialog.Description class="text-[13px]">{hint}</Dialog.Description>
</header>
<div class="thin-scroll flex min-h-0 flex-col gap-5 py-5 ps-6 pe-4">
  {@render children()}
</div>
<footer class="flex shrink-0 flex-col gap-3 px-6 pt-1 pb-6">
  {@render footer()}
</footer>
