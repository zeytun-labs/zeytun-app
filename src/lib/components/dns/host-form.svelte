<script lang="ts">
  import { HugeiconsIcon } from "@hugeicons/svelte";
  import { Add01Icon, Cancel01Icon, Delete02Icon } from "@hugeicons/core-free-icons";
  import { FIELD } from "$lib/components/servers/look";
  import Panel from "$lib/components/servers/panel.svelte";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Spinner } from "$lib/components/ui/spinner";
  import { Switch } from "$lib/components/ui/switch";
  import { readDnsName, readHostAddresses, type HostName } from "$lib/core/dns";
  import { dnsView as view } from "./view.svelte";

  let { host = null }: { host?: HostName | null } = $props();

  // The page makes a new form for every name, so these are read once.
  // svelte-ignore state_referenced_locally
  let name = $state(host?.domain ?? "");
  // svelte-ignore state_referenced_locally
  let addresses = $state<string[]>(host ? [...host.addresses] : [""]);

  const readName = $derived.by(() => {
    const read = readDnsName(name);
    if ("value" in read && read.value !== host?.domain && view.hosts.some((item) => item.domain === read.value)) {
      return { problem: "This name is already in the list" };
    }
    return read;
  });
  const readList = $derived(readHostAddresses(addresses));
  const problem = $derived("problem" in readName ? readName.problem : "problem" in readList ? readList.problem : null);
  const changed = $derived(
    !host ||
      !("value" in readName) ||
      !("value" in readList) ||
      readName.value !== host.domain ||
      readList.value.join() !== host.addresses.join(),
  );

  function save() {
    if (!("value" in readName) || !("value" in readList) || !changed) return;
    void view.saveHost(
      { domain: readName.value, addresses: readList.value, enabled: host?.enabled ?? true },
      host?.domain ?? null,
    );
  }
</script>

<Panel
  title={host?.domain ?? "Add a name"}
  subtitle="Always opens the address you set here."
  onclose={() => (view.panel = null)}
>
  {#snippet actions()}
    {#if host}
      {@const domain = host.domain}
      <Switch
        checked={host.enabled}
        aria-label="Use this name"
        onCheckedChange={(enabled: boolean) => void view.turn([domain], enabled)}
      />
    {/if}
  {/snippet}
  <form
    id="dns-host-form"
    class="flex flex-col gap-5"
    onsubmit={(event) => {
      event.preventDefault();
      save();
    }}
  >
    <label class="block">
      <span class="mb-2.5 block text-[13px] font-medium">Name</span>
      <!-- svelte-ignore a11y_autofocus -->
      <Input
        bind:value={name}
        class={FIELD}
        placeholder="nas.home"
        aria-invalid={"problem" in readName && name.trim() !== ""}
        spellcheck={false}
        autocapitalize="off"
        autofocus={!host}
      />
      {#if "problem" in readName && name.trim()}
        <span class="text-destructive mt-2 block px-1 text-xs">{readName.problem}</span>
      {/if}
    </label>
    <div>
      <h3 class="mb-2.5 text-[13px] font-medium">{addresses.length > 1 ? "Addresses" : "Address"}</h3>
      <div class="flex flex-col gap-2">
        {#each addresses as _, i (i)}
          <div class="flex items-center gap-1.5">
            <Input
              bind:value={addresses[i]}
              class="{FIELD} min-w-0 flex-1"
              placeholder="192.168.1.40"
              aria-label="Address {i + 1}"
              spellcheck={false}
              autocapitalize="off"
            />
            {#if addresses.length > 1}
              <Button
                type="button"
                variant="ghost"
                size="icon-sm"
                aria-label="Remove address {i + 1}"
                onclick={() => addresses.splice(i, 1)}
              >
                <HugeiconsIcon icon={Cancel01Icon} />
              </Button>
            {/if}
          </div>
        {/each}
      </div>
      {#if "problem" in readList && addresses.some((address) => address.trim())}
        <p class="text-destructive mt-2 px-1 text-xs">{readList.problem}</p>
      {/if}
      <Button type="button" variant="secondary" size="lg" class="mt-2.5 w-full" onclick={() => addresses.push("")}>
        <HugeiconsIcon icon={Add01Icon} />
        Add another address
      </Button>
    </div>
  </form>
  {#snippet footer()}
    {#if changed}
      <Button type="submit" form="dns-host-form" size="lg" disabled={!!problem || view.busy} title={problem ?? undefined}>
        {#if view.busy}<Spinner class="size-4" />{/if}
        {host ? "Save" : "Add name"}
      </Button>
    {/if}
    {#if host}
      {@const domain = host.domain}
      <Button
        variant="secondary"
        size="lg"
        class="text-destructive hover:bg-destructive-tint"
        onclick={() => void view.delete([domain])}
      >
        <HugeiconsIcon icon={Delete02Icon} />
        Delete name
      </Button>
    {/if}
  {/snippet}
</Panel>
