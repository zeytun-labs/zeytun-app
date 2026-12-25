<script lang="ts">
  import { renderSVG } from "uqr";
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Alert02Icon, Copy01Icon, Download04Icon, Link04Icon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { coreProxyExportLink } from "$lib/core/api";
  import { splitFlag } from "$lib/core/server-view";
  import { errorMessage } from "$lib/errors";
  import { appToast } from "$lib/toast";
  import Flag from "./flag.svelte";
  import Panel from "./panel.svelte";
  import { serversView as view } from "./view.svelte";

  let {
    title,
    serverTag = null,
    url = null,
    onclose,
  }: {
    title: string;
    /** Share this server… */
    serverTag?: string | null;
    /** …or this subscription link. */
    url?: string | null;
    onclose: () => void;
  } = $props();

  const label = $derived(splitFlag(title));
  let exported = $state<string | null>(null);
  let problem = $state<string | null>(null);
  $effect(() => {
    exported = null;
    problem = null;
    if (!serverTag) return;
    let cancelled = false;
    coreProxyExportLink(serverTag).then(
      (value) => !cancelled && (exported = value),
      (error) => !cancelled && (problem = errorMessage(error)),
    );
    return () => (cancelled = true);
  });
  const link = $derived(url ?? exported);

  const svg = $derived.by(() => {
    if (!link) return "";
    try {
      return renderSVG(link, { whiteColor: "#ffffff", blackColor: "#0c0c09", border: 3 });
    } catch {
      return "";
    }
  });

  /** Fixed black on white in both themes: phones can't read a tinted code. */
  async function saveImage() {
    const size = 1024;
    const image = new Image();
    const source = svg.replace("<svg ", `<svg width="${size}" height="${size}" `);
    image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(source)}`;
    try {
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = size;
      canvas.getContext("2d")!.drawImage(image, 0, 0, size, size);
      const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/png"));
      if (!blob) throw new Error("The image could not be made.");
      const href = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = href;
      a.download = `${label.name.replace(/[^\p{L}\p{N}_-]+/gu, "-") || "server"}.png`;
      a.click();
      setTimeout(() => URL.revokeObjectURL(href), 10_000);
      appToast.success("Saved to Downloads", { description: a.download });
    } catch (error) {
      appToast.error(error, { title: "Couldn't save the image" });
    }
  }
</script>

<Panel title="Share {label.name}" subtitle="Scan it with Zeytun or another app." {onclose}>
  {#snippet icon()}
    {#if serverTag}
      <Flag flag={label.flag} large />
    {:else}
      <HugeiconsIcon icon={Link04Icon} class="text-muted-foreground size-7 shrink-0" />
    {/if}
  {/snippet}

  {#if problem || (link && !svg)}
    <p class="bg-destructive-tint text-destructive rounded-2xl px-4 py-3 text-[13px] leading-5">
      {problem ?? "This link is too long for a code. Copy it instead."}
    </p>
  {:else}
    <div
      role="img"
      aria-label="Code for {label.name}"
      class="mx-auto aspect-square w-full max-w-80 overflow-hidden rounded-[28px] bg-white p-3 [&_svg]:size-full"
    >
      {@html svg}
    </div>
  {/if}
  <p class="text-muted-foreground flex items-center gap-2.5 px-1 text-xs">
    <HugeiconsIcon icon={Alert02Icon} class="size-4.5 shrink-0" />
    Anyone who has this code can use your {serverTag ? "server" : "subscription"}.
  </p>

  {#snippet footer()}
    <Button size="lg" disabled={!link} onclick={() => link && void view.copyText(link)}>
      <HugeiconsIcon icon={Copy01Icon} />
      Copy link
    </Button>
    <Button variant="secondary" size="lg" disabled={!svg} onclick={() => void saveImage()}>
      <HugeiconsIcon icon={Download04Icon} />
      Save as an image
    </Button>
  {/snippet}
</Panel>
