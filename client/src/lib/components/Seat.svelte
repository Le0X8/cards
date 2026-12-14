<script lang="ts">
	import Card from '#c/Card.svelte';
	import type { PlayerView, SeatInfo } from '#lib/types';
	import { Bot, Crown, Flag, Megaphone, WifiOff, X } from '@lucide/svelte';

	let {
		seat,
		info,
		player,
		x,
		y,
		active,
		buuh,
		canReport,
		onreport,
		compact = false,
		host = false
	}: {
		seat: number;
		info: SeatInfo;
		player: PlayerView;
		x: number;
		y: number;
		/** It's this player's turn (or choice). */
		active: boolean;
		buuh: boolean;
		canReport: boolean;
		onreport: () => void;
		/** Small screens: a small tile in a row instead of a spot on the arc. */
		compact?: boolean;
		/** This player is the host. */
		host?: boolean;
	} = $props();

	let backs = $derived(Math.min(player.cards, 5));
	let count = $derived(player.more ? `${player.cards}+` : String(player.cards));
	let confirming = $state(false);
	const statusText: Record<string, string> = {
		pre_win: 'pre-win',
		won: 'finished',
		kicked: 'kicked'
	};
</script>

{#if compact}
	<div class="relative flex w-[4.5rem] shrink-0 flex-col items-center gap-0.5">
		<div class="relative" data-seat={seat}>
			<Card faceUp={false} size="xs" />
			<span
				class="absolute -right-2.5 -bottom-1.5 rounded-full bg-zinc-900 px-1 text-[0.65rem] font-bold tabular-nums"
			>
				{count}
			</span>
			{#if buuh}
				<div
					class="absolute -top-6 left-1/2 flex -translate-x-1/2 items-center gap-0.5 rounded-xl bg-white px-1.5 py-0.5 text-xs font-black text-zinc-900 shadow-lg"
				>
					<Megaphone size={12} /> BUUH!
				</div>
			{/if}
		</div>
		<div
			class={[
				'flex max-w-full items-center rounded-full px-1.5 py-0.5 text-[0.7rem] transition-colors',
				active ? 'bg-amber-300 text-zinc-900' : 'bg-black/40',
				player.status !== 'active' && 'opacity-60'
			]}
		>
			{#if host}<Crown size={10} class="mr-0.5 shrink-0" aria-label="Host" />{/if}
			<span class="truncate font-semibold">{info.name}</span>
		</div>
		<div class="flex h-5 items-center gap-0.5 text-[0.65rem]">
			{#if statusText[player.status]}
				<span class="rounded bg-black/40 px-1">{statusText[player.status]}</span>
			{/if}
			{#if info.bot}
				<span class="rounded bg-zinc-700 p-0.5" title="Bot player"><Bot size={11} /></span>
			{:else if !info.connected}
				<span class="rounded bg-red-900/70 p-0.5" title="Offline, a bot plays">
					<WifiOff size={11} />
				</span>
			{:else if info.afk}
				<span class="rounded bg-zinc-700 p-0.5" title="AFK, a bot plays"><Bot size={11} /></span>
			{/if}
			{#if player.reported_by_you}
				<span class="rounded bg-orange-800/80 p-0.5" title="Reported"><Flag size={11} /></span>
			{:else if canReport}
				<button
					type="button"
					class={[
						'flex items-center gap-0.5 rounded p-0.5',
						confirming ? 'bg-orange-600 px-1 font-semibold' : 'bg-black/30'
					]}
					aria-label="Report {info.name} for smuggling"
					onclick={() => {
						if (confirming) onreport();
						confirming = !confirming;
					}}
				>
					<Flag size={11} />{#if confirming}Report?{/if}
				</button>
			{/if}
		</div>
	</div>
{:else}
	<div
		class="absolute flex w-28 -translate-x-1/2 -translate-y-1/2 flex-col items-center gap-1 sm:w-40"
		style:left="{x}%"
		style:top="{y}%"
	>
		<div class="relative flex h-14 items-center justify-center" data-seat={seat}>
			{#each { length: backs }, i (i)}
				<div
					class="-ml-4 transition-transform duration-300 first:ml-0"
					style:transform="rotate({(i - (backs - 1) / 2) * 9}deg) translateY({Math.abs(
						i - (backs - 1) / 2
					) * 2}px)"
				>
					<Card faceUp={false} size="xs" />
				</div>
			{/each}
			{#if buuh}
				<div
					class="absolute -top-8 flex items-center gap-1 rounded-2xl bg-white px-3 py-1 text-lg font-black text-zinc-900 shadow-lg"
				>
					<Megaphone size={18} /> BUUH!
				</div>
			{/if}
		</div>
		<div
			class={[
				'flex max-w-full items-center gap-2 rounded-full px-2.5 py-1 text-xs whitespace-nowrap transition-colors sm:px-3 sm:text-sm',
				active ? 'bg-amber-300 text-zinc-900' : 'bg-black/40',
				player.status !== 'active' && 'opacity-60'
			]}
		>
			{#if host}<Crown size={14} class="-mr-1 shrink-0" aria-label="Host" />{/if}
			<span class="max-w-16 truncate font-semibold sm:max-w-24">{info.name}</span>
			<span class="tabular-nums">{count}</span>
		</div>
		<div class="flex h-6 flex-wrap items-center justify-center gap-1 text-xs">
			{#if statusText[player.status]}
				<span class="rounded bg-black/40 px-1.5 py-0.5">{statusText[player.status]}</span>
			{/if}
			{#if info.bot}
				<span class="flex items-center gap-1 rounded bg-zinc-700 px-1.5 py-0.5" title="Bot player">
					<Bot size={12} /> bot
				</span>
			{:else if !info.connected}
				<span
					class="flex items-center gap-1 rounded bg-red-900/70 px-1.5 py-0.5"
					title="Offline, a bot plays"
				>
					<WifiOff size={12} /><Bot size={12} />
				</span>
			{:else if info.afk}
				<span
					class="flex items-center gap-1 rounded bg-zinc-700 px-1.5 py-0.5"
					title="AFK, a bot plays"
				>
					AFK <Bot size={12} />
				</span>
			{/if}
			{#if player.reported_by_you}
				<span class="flex items-center gap-1 rounded bg-orange-800/80 px-1.5 py-0.5">
					<Flag size={12} /> reported
				</span>
			{:else if canReport}
				{#if confirming}
					<button
						type="button"
						class="flex items-center gap-1 rounded bg-orange-600 px-1.5 py-0.5 font-semibold hover:bg-orange-500"
						onclick={() => {
							confirming = false;
							onreport();
						}}
					>
						<Flag size={12} /> Report?
					</button>
					<button
						type="button"
						class="rounded bg-black/40 px-1 py-0.5"
						onclick={() => (confirming = false)}
						aria-label="Cancel"
					>
						<X size={14} />
					</button>
				{:else}
					<button
						type="button"
						class="flex items-center gap-1 rounded bg-black/30 px-1.5 py-0.5 hover:bg-orange-700"
						title="Report this player for smuggling (wrong reports cost 2 cards)"
						onclick={() => (confirming = true)}
					>
						<Flag size={12} /> report
					</button>
				{/if}
			{/if}
		</div>
	</div>
{/if}
