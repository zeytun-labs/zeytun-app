<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Alert02Icon, Download04Icon, Link04Icon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import { coreProxyExportLink } from "$lib/core/api";
  import { qrArt, qrSvg } from "$lib/core/qr";
  import { splitFlag } from "$lib/core/server-view";
  import { errorMessage } from "$lib/errors";
  import { appToast } from "$lib/toast";
  import Flag from "./flag.svelte";
  import Panel from "./panel.svelte";
  import QrCode from "./qr-code.svelte";
  import CopyMark from "$lib/components/copy-mark.svelte";
  import { useCopied } from "$lib/composables/use-copied.svelte";

  const clip = useCopied();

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

  const art = $derived.by(() => {
    if (!link) return null;
    try {
      return qrArt(link);
    } catch {
      return null;
    }
  });

  /** Always the light look: the picture may be opened or printed anywhere. */
  async function saveImage() {
    if (!art) return;
    const size = 1024;
    const image = new Image();
    image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(qrSvg(art, size))}`;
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

  {#if problem || (link && !art)}
    <p class="bg-destructive-tint text-destructive rounded-2xl px-4 py-3 text-[13px] leading-5">
      {problem ?? "This link is too long for a code. Copy it instead."}
    </p>
  {:else if art}
    <QrCode {art} label="Code for {label.name}" />
  {:else}
    <div class="bg-muted mx-auto aspect-square w-full max-w-80 rounded-[28px]"></div>
  {/if}
  <p class="text-muted-foreground flex items-center gap-2.5 px-1 text-xs">
    <HugeiconsIcon icon={Alert02Icon} class="size-4.5 shrink-0" />
    Anyone who has this code can use your {serverTag ? "server" : "subscription"}.
  </p>

  {#snippet footer()}
    <Button size="lg" disabled={!link} onclick={() => link && void clip.copy(link, "Couldn't copy the link")}>
      <CopyMark copied={clip.copied} label="Copy link" iconClass="" />
    </Button>
    <Button variant="secondary" size="lg" disabled={!art} onclick={() => void saveImage()}>
      <HugeiconsIcon icon={Download04Icon} />
      Save as an image
    </Button>
  {/snippet}
</Panel>
