<script lang="ts">
	import { Toaster as Sonner, type ToasterProps as SonnerProps } from "svelte-sonner";
	import { themePreference } from "$lib/theme.svelte.js";
	import { HugeiconsIcon } from "@hugeicons/svelte"
	import { Loading03Icon } from '@hugeicons/core-free-icons';
	import { CheckmarkCircle02Icon } from '@hugeicons/core-free-icons';
	import { MultiplicationSignCircleIcon } from '@hugeicons/core-free-icons';
	import { InformationCircleIcon } from '@hugeicons/core-free-icons';
	import { Alert02Icon } from '@hugeicons/core-free-icons';

	let { ...restProps }: SonnerProps = $props();
</script>

<!-- Inline vars on the toaster root override svelte-sonner's own theme. -->
<Sonner
	theme={restProps.theme ?? (themePreference.value === "system" ? "system" : themePreference.value)}
	closeButton
	class="toaster group"
	style="--border-radius: 20px; --normal-bg: var(--color-card); --normal-text: var(--color-card-foreground); --normal-border: var(--color-border); --normal-bg-hover: var(--color-muted);"
	{...restProps}
>
	{#snippet loadingIcon()}
		<HugeiconsIcon icon={Loading03Icon} strokeWidth={2} class="size-4 animate-spin text-muted-foreground" />
	{/snippet}
	{#snippet successIcon()}
		<HugeiconsIcon icon={CheckmarkCircle02Icon} strokeWidth={2} class="size-4 text-primary" />
	{/snippet}
	{#snippet errorIcon()}
		<HugeiconsIcon icon={MultiplicationSignCircleIcon} strokeWidth={2} class="size-4 text-destructive" />
	{/snippet}
	{#snippet infoIcon()}
		<HugeiconsIcon icon={InformationCircleIcon} strokeWidth={2} class="size-4 text-muted-foreground" />
	{/snippet}
	{#snippet warningIcon()}
		<HugeiconsIcon icon={Alert02Icon} strokeWidth={2} class="size-4 text-warning" />
	{/snippet}
</Sonner>

<style>
	/* beats the component's own [data-styled='true'] rule via higher specificity */
	:global([data-sonner-toaster] [data-sonner-toast][data-styled="true"]) {
		gap: 12px;
		padding: 14px 16px;
		box-shadow: 0 8px 32px -4px rgb(0 0 0 / 0.2);
	}

	:global([data-sonner-toaster] [data-sonner-toast][data-styled="true"] [data-title]) {
		font-weight: 500;
	}

	:global([data-sonner-toaster] [data-sonner-toast][data-styled="true"] [data-description]) {
		color: var(--color-muted-foreground);
		font-size: 12px;
	}

	:global([data-sonner-toaster] [data-sonner-toast][data-styled="true"] [data-button]),
	:global([data-sonner-toaster] [data-sonner-toast][data-styled="true"] [data-cancel]) {
		border-radius: 9999px;
		height: 32px;
		padding-left: 12px;
		padding-right: 12px;
		font-size: 13px;
		font-weight: 500;
		background: var(--color-secondary);
		color: var(--color-secondary-foreground);
		transition: background-color 150ms ease;
	}

	:global([data-sonner-toaster] [data-sonner-toast][data-styled="true"] [data-button]:hover) {
		background: var(--color-chart-5);
	}
</style>
