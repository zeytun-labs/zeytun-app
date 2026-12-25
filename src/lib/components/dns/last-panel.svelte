<script lang="ts">
  import { ArrowRight02Icon } from "@hugeicons/core-free-icons";
  import Panel from "$lib/components/servers/panel.svelte";
  import { defaultServer } from "$lib/core/dns";
  import DnsIcon from "./dns-icon.svelte";
  import LookedUpBy from "./looked-up-by.svelte";
  import { dnsView as view } from "./view.svelte";
</script>

<Panel title="Everything else" subtitle="Names no rule above matched" onclose={() => (view.panel = null)}>
  {#snippet icon()}<DnsIcon icon={ArrowRight02Icon} size="large" />{/snippet}
  <LookedUpBy value={defaultServer(view.dns)} block={false} onpick={(tag) => void view.setDefault(tag)} />
  <p class="text-muted-foreground text-xs leading-4.5">
    Names inside your network, like printer.local, are always looked up by this computer.
  </p>
</Panel>
