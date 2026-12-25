<script lang="ts">
  // Shown before the system's own question, so a password window never comes
  // out of nowhere.
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Plug01Icon } from "@hugeicons/core-free-icons";
  import { Button } from "$lib/components/ui/button";
  import * as Dialog from "$lib/components/ui/dialog";
  import { platform } from "$lib/platform";
  import { insteadOfTun } from "$lib/power";
  import { powerStore } from "$lib/stores/power.svelte";
  import { appToast } from "$lib/toast";

  const words = {
    macos: {
      title: "Your Mac will ask for your password",
      text: "Zeytun installs a small helper so TUN can cover every app. You type your password into the macOS window, not here. It asks again only after some updates.",
      button: "Continue",
    },
    windows: {
      title: "Windows will ask for permission",
      text: "TUN needs administrator access. Zeytun closes and opens again to get it.",
      button: "Restart as administrator",
    },
    linux: {
      title: "Your system will ask for your password",
      text: "Zeytun needs permission to create the TUN network. It asks again only after an update.",
      button: "Continue",
    },
  }[platform];
  const other = insteadOfTun(platform);

  async function useOther() {
    powerStore.askingPermission = false;
    try {
      await powerStore.setMode(other.mode);
      await powerStore.start();
    } catch (error) {
      appToast.error(error, { title: "Couldn't change which apps to cover" });
    }
  }
</script>

<Dialog.Root
  open={powerStore.askingPermission}
  onOpenChange={(open) => !open && powerStore.refusePermission()}
>
  <Dialog.Content
    class="bg-card border-border gap-0 rounded-[28px] border p-6 ring-0 sm:max-w-88"
    onOpenAutoFocus={(event) => {
      event.preventDefault();
      (event.currentTarget as HTMLElement | null)?.querySelector<HTMLElement>("[data-main]")?.focus();
    }}
  >
    <span class="bg-muted flex size-13 items-center justify-center rounded-2xl">
      <HugeiconsIcon icon={Plug01Icon} class="text-muted-foreground size-6" />
    </span>
    <Dialog.Title class="mt-5 text-xl leading-7 font-semibold tracking-tight text-balance">{words.title}</Dialog.Title>
    <Dialog.Description class="mt-3 text-[13px] leading-[18px]">{words.text}</Dialog.Description>
    <div class="mt-8 flex flex-col gap-3">
      <Button size="lg" data-main onclick={() => void powerStore.start({ allowed: true })}>{words.button}</Button>
      <Button size="lg" variant="secondary" onclick={() => void useOther()}>Use {other.title} instead</Button>
    </div>
  </Dialog.Content>
</Dialog.Root>
