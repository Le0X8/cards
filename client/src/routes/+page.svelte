<script lang="ts">
	import EndOverlay from '#c/EndOverlay.svelte';
	import Home from '#c/Home.svelte';
	import Lobby from '#c/Lobby.svelte';
	import RulesPanel from '#c/RulesPanel.svelte';
	import Table from '#c/Table.svelte';
	import Tooltip from '#c/Tooltip.svelte';
	import { conn } from '#lib/net.svelte';
	import { ui } from '#lib/ui.svelte';
	import { replaceState } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { BookOpen } from '@lucide/svelte';
	import { onMount } from 'svelte';

	conn.start();

	// The address bar shows the invite link while in a lobby, so it can be shared from there.
	// An invite link stays until the start screen has used it (to join or not).
	let mounted = $state(false);
	onMount(() => (mounted = true));
	$effect(() => {
		if (!mounted) return;
		let search: string | null = null;
		if (conn.lobby) search = `?invite=${conn.lobby.code}`;
		else if (conn.game || conn.inviteUsed) search = '';
		// `location`, not `page.url`: shallow replaceState() calls don't update `page.url`.
		if (search !== null && location.search !== search) {
			// Only the query string of this page changes; the path comes from resolve().
			// eslint-disable-next-line svelte/no-navigation-without-resolve
			void replaceState(`${resolve('/')}${search}`, {});
		}
	});

	$effect(() => {
		if (!conn.toast) return;
		const timer = setTimeout(() => (conn.toast = null), 3500);
		return () => clearTimeout(timer);
	});
</script>

<svelte:head>
	<title>Cards</title>
</svelte:head>

<div class="relative h-full w-full">
	{#if conn.game}
		<Table game={conn.game} />
	{:else if conn.lobby}
		<Lobby lobby={conn.lobby} />
	{:else}
		<Home />
	{/if}

	<button
		type="button"
		class="absolute top-3 left-3 z-[60] flex btn items-center gap-1.5 py-1! text-xs!"
		onclick={() => (ui.rulesOpen ? (ui.rulesOpen = false) : ui.openRules())}
		title="Rules (?)"
	>
		<BookOpen size={16} /> <span class="hidden sm:inline">Rules</span>
	</button>
	<RulesPanel />
	<Tooltip />

	{#if conn.ended}
		<EndOverlay ended={conn.ended} />
	{/if}

	{#if conn.toast}
		<div
			class="absolute top-4 left-1/2 z-[80] -translate-x-1/2 rounded-xl bg-red-900 px-4 py-2 shadow-xl"
			role="alert"
		>
			{conn.toast}
		</div>
	{/if}
</div>
