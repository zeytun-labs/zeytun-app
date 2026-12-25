<script lang="ts">
  import { Input } from "$lib/components/ui/input";
  import { FIELD } from "$lib/components/servers/look";

  let { value, onsave }: { value: string; onsave: (note: string) => void } = $props();

  // What is typed stays put while the page refreshes around it.
  let typed = $state<string | null>(null);

  function save() {
    const note = typed?.trim();
    typed = null;
    if (note !== undefined && note !== value) onsave(note);
  }
</script>

<label class="block">
  <span class="mb-2.5 block text-[13px] font-medium">Note</span>
  <Input
    class={FIELD}
    value={typed ?? value}
    placeholder="Why is this here?"
    maxlength={200}
    oninput={(event) => (typed = event.currentTarget.value)}
    onblur={save}
    onkeydown={(event) => event.key === "Enter" && event.currentTarget.blur()}
  />
</label>
