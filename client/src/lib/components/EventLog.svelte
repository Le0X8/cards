<script lang="ts">
	import type { LogEntry } from '#lib/net.svelte';
	import { ChevronDown, ChevronRight, History, X } from '@lucide/svelte';
	import { fly } from 'svelte/transition';

	let {
		entries,
		sheetOpen = false,
		onclose
	}: {
		entries: LogEntry[];
		/** Small screens: shown as a sheet from the bottom. */
		sheetOpen?: boolean;
		onclose?: () => void;
	} = $props();

	let open = $state(localStorage.getItem('cards-log') !== 'closed');
	let panel = $state<HTMLElement>();
	let sheet = $state<HTMLElement>();

	// Keep the newest entry in view.
	$effect(() => {
		void entries.length;
		for (const el of [panel, sheet]) if (el) el.scrollTop = el.scrollHeight;
	});

	function toggle() {
		open = !open;
		localStorage.setItem('cards-log', open ? 'open' : 'closed');
	}
</script>

{#snippet lines()}
	{#each entries as entry (entry.id)}
		{#if entry.kind === 'turn'}
			<div
				class="mt-1.5 flex items-center gap-2 text-[0.65rem] tracking-wider text-white/40 uppercase"
			>
				<span class="h-px flex-1 bg-white/15"></span>{entry.text}<span
					class="h-px flex-1 bg-white/15"
				></span>
			</div>
		{:else}
			<div class={entry.kind === 'mine' ? 'text-amber-200' : 'text-white/75'}>{entry.text}</div>
		{/if}
	{/each}
{/snippet}

<!-- Wide screens: a panel in the corner -->
<section
	class="absolute right-3 bottom-3 z-30 hidden w-72 flex-col overflow-hidden rounded-xl bg-black/45 text-xs shadow-lg lg:flex"
>
	<button
		type="button"
		class="flex items-center justify-between px-3 py-2 text-left font-semibold hover:bg-white/5"
		onclick={toggle}
		aria-expanded={open}
	>
		<span class="flex items-center gap-1.5"><History size={14} /> What happened</span>
		{#if open}<ChevronDown size={16} class="text-white/50" />{:else}<ChevronRight
				size={16}
				class="text-white/50"
			/>{/if}
	</button>
	{#if open}
		<div bind:this={panel} class="flex h-44 flex-col gap-0.5 overflow-y-auto px-3 pb-2">
			{@render lines()}
		</div>
	{/if}
</section>

<!-- Small screens: a sheet from the bottom -->
{#if sheetOpen}
	<button
		type="button"
		class="fixed inset-0 z-[68] bg-black/40 lg:hidden"
		onclick={onclose}
		aria-label="Close"
	></button>
	<section
		class="fixed inset-x-0 bottom-0 z-[69] flex max-h-[60dvh] flex-col rounded-t-2xl bg-zinc-900 text-sm shadow-2xl lg:hidden"
		transition:fly={{ y: 300, duration: 200 }}
	>
		<header class="flex items-center justify-between px-4 py-3 font-semibold">
			<span class="flex items-center gap-2"><History size={16} /> What happened</span>
			<button
				type="button"
				class="rounded-lg p-1 hover:bg-white/10"
				onclick={onclose}
				aria-label="Close"
			>
				<X size={20} />
			</button>
		</header>
		<div bind:this={sheet} class="flex flex-col gap-1 overflow-y-auto px-4 pb-4">
			{@render lines()}
		</div>
	</section>
{/if}
