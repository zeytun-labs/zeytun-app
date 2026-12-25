<script lang="ts" module>
  import { SvelteMap } from "svelte/reactivity";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { getProcessIcon } from "$lib/core/api";

  /** Icons by app name, each looked up once however many rows show it. */
  const icons = new SvelteMap<string, string | null>();
  const asked = new Set<string>();

  function ask(name: string, path: string) {
    // Without its path an app may not be found, so a later path asks again.
    const key = path ? name : `${name}|?`;
    if (icons.get(name) || asked.has(key) || (!path && asked.has(name))) return;
    asked.add(key);
    getProcessIcon(name, path).then(
      (file) => file && icons.set(name, convertFileSrc(file)),
      () => {},
    );
  }
</script>

<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { CommandLineIcon } from "@hugeicons/core-free-icons";

  let {
    name,
    path = "",
    class: className = "",
  }: { name?: string; path?: string; class?: string } = $props();

  const app = $derived(name || path.split(/[/\\]/).pop() || "");
  $effect(() => {
    if (app) ask(app, path);
  });
  const image = $derived(icons.get(app));
</script>

{#if image}
  <img src={image} alt="" class="object-contain {className}" />
{:else}
  <HugeiconsIcon icon={CommandLineIcon} class="text-muted-foreground/60 {className}" />
{/if}
