<script lang="ts">
	import { conn, type Ended } from '#lib/net.svelte';
	import { Home, LoaderCircle, LogOut, Medal, RotateCcw, Trophy } from '@lucide/svelte';

	let { ended }: { ended: Ended } = $props();
	let isHost = $derived(conn.you !== null && conn.you === conn.host);
	/** Gold, silver, bronze. */
	const medalColors = ['text-amber-400', 'text-zinc-300', 'text-orange-400'];
</script>

<div class="absolute inset-0 z-[70] flex items-center justify-center bg-black/60 p-6">
	<div class="flex w-full max-w-sm flex-col gap-4 rounded-2xl bg-zinc-900 p-6 shadow-2xl">
		{#if ended.kind === 'game_over'}
			<h2 class="text-2xl font-bold">Game over</h2>
			<ol class="flex flex-col gap-2">
				{#each ended.ranking as r (r.seat)}
					<li
						class={[
							'flex gap-3 rounded-xl px-4 py-2',
							r.id === conn.you ? 'bg-amber-300 text-zinc-900' : 'bg-zinc-800'
						]}
					>
						<span class="flex w-8 items-center">
							{#if r.place === 1}
								<Trophy size={20} class={r.id === conn.you ? '' : medalColors[0]} />
							{:else if r.place <= 3}
								<Medal size={20} class={r.id === conn.you ? '' : medalColors[r.place - 1]} />
							{:else}
								{r.place}.
							{/if}
						</span>
						<span class="truncate">{r.name}</span>
					</li>
				{/each}
			</ol>
		{:else if ended.kind === 'kicked'}
			<h2 class="text-2xl font-bold">You were kicked</h2>
			<p class="text-zinc-400">{ended.reason}</p>
		{:else}
			<h2 class="text-2xl font-bold">Game aborted</h2>
			<p class="text-zinc-400">{ended.reason}</p>
		{/if}
		{#if ended.kind === 'game_over'}
			{#if isHost}
				<button
					type="button"
					class="flex btn-primary items-center justify-center gap-2 rounded-xl px-4 py-3"
					onclick={() => conn.send({ type: 'restart' })}
				>
					<RotateCcw size={18} /> New game
				</button>
				<p class="text-center text-xs text-zinc-500">
					Opens the lobby again with the same code. Everyone still here comes along.
				</p>
			{:else}
				<p class="flex items-center justify-center gap-2 text-sm text-zinc-400">
					<LoaderCircle size={16} class="animate-spin" /> Waiting for the host to start a new game...
				</p>
			{/if}
			<button
				type="button"
				class="flex items-center justify-center gap-2 rounded-xl bg-zinc-700 px-4 py-3 font-semibold transition hover:bg-zinc-600"
				onclick={() => conn.leave()}
			>
				<LogOut size={18} /> Leave
			</button>
		{:else}
			<button
				type="button"
				class="flex btn-primary items-center justify-center gap-2 rounded-xl px-4 py-3"
				onclick={() => conn.home()}
			>
				<Home size={18} /> Back to the start
			</button>
		{/if}
	</div>
</div>
