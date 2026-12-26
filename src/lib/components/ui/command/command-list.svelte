<script lang="ts">
	import { Command as CommandPrimitive } from "bits-ui";
	import { slidingHighlight } from "$lib/actions/sliding-highlight";
	import { cn } from "$lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		...restProps
	}: CommandPrimitive.ListProps = $props();

	$effect(() => {
		if (!ref) return;
		return slidingHighlight(ref, {
			items: '[data-slot="command-item"]',
			hover: "bg-muted",
			radius: "rounded-sm",
			behind: true,
		}).destroy;
	});
</script>

<CommandPrimitive.List
	bind:ref
	data-slot="command-list"
	class={cn("no-scrollbar max-h-72 scroll-py-1 outline-none overflow-x-hidden overflow-y-auto", className)}
	{...restProps}
/>
