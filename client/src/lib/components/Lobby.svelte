<script lang="ts">
	import QrCode from '#c/QrCode.svelte';
	import { conn } from '#lib/net.svelte';
	import { canShare, copyText, inviteLink } from '#lib/share';
	import type { LobbyMsg } from '#lib/types';
	import { Bot, Check, Copy, Crown, Link, LogOut, Play, Share2, UserX } from '@lucide/svelte';

	let { lobby }: { lobby: LobbyMsg } = $props();

	let isHost = $derived(lobby.host === conn.you);
	let link = $derived(inviteLink(lobby.code));
	let receivedAt = $derived.by(() => {
		void lobby;
		return Date.now();
	});
	let now = $state(Date.now());
	$effect(() => {
		const timer = setInterval(() => (now = Date.now()), 1000);
		return () => clearInterval(timer);
	});
	let left = $derived(Math.max(0, lobby.expires_in_ms - (now - receivedAt)));
	let minutes = $derived(
		`${Math.floor(left / 60000)}:${String(Math.floor(left / 1000) % 60).padStart(2, '0')}`
	);
	const TURN_SECONDS = [5, 15, 30, 60, 90, 120];
	/** Bots can be added while there are fewer players than this (`MAX_WITH_BOTS` on the server). */
	const MAX_WITH_BOTS = 8;
	const timeLabel = (secs: number) =>
		secs < 60 ? `${secs}s` : `${Math.floor(secs / 60)}m${secs % 60 ? ` ${secs % 60}s` : ''}`;

	/** Which button just copied something. */
	let copied = $state<'code' | 'link' | null>(null);
	async function copy(what: 'code' | 'link') {
		if (await copyText(what === 'code' ? lobby.code : link)) {
			copied = what;
			setTimeout(() => (copied = null), 1500);
		} else {
			conn.toast = "Couldn't copy, please copy it by hand";
		}
	}
	async function share() {
		try {
			await navigator.share({ title: 'Join my card game', text: `Code: ${lobby.code}`, url: link });
		} catch {
			// cancelled
		}
	}
</script>

<div class="flex h-full flex-col items-center overflow-y-auto p-4 pt-14 sm:justify-center sm:p-6">
	<div class="flex w-full max-w-3xl flex-col gap-6 sm:flex-row sm:items-start sm:justify-center">
		<!-- Invite -->
		<section class="flex flex-col items-center gap-3">
			<span class="text-sm text-zinc-400">Invite code</span>
			<span
				class="rounded-2xl bg-zinc-900 px-5 py-2 font-mono text-4xl tracking-[0.25em] sm:text-5xl"
			>
				{lobby.code}
			</span>
			<div class="flex flex-wrap justify-center gap-2 text-sm">
				<button type="button" class="flex btn items-center gap-1.5" onclick={() => copy('code')}>
					{#if copied === 'code'}<Check size={16} /> Copied{:else}<Copy size={16} /> Copy code{/if}
				</button>
				<button type="button" class="flex btn items-center gap-1.5" onclick={() => copy('link')}>
					{#if copied === 'link'}<Check size={16} /> Copied{:else}<Link size={16} /> Copy link{/if}
				</button>
				{#if canShare()}
					<button type="button" class="flex btn items-center gap-1.5" onclick={share}>
						<Share2 size={16} /> Share
					</button>
				{/if}
			</div>
			<div class="w-44 sm:w-52">
				<QrCode text={link} label="QR code with the invite link" />
			</div>
			<span class="text-center text-xs text-zinc-500">Scan to join · expires in {minutes}</span>
		</section>

		<!-- Players and settings -->
		<section class="flex w-full max-w-sm flex-col gap-5 self-center sm:self-start">
			<ul class="flex flex-col gap-2">
				{#each lobby.players as p (p.id)}
					<li class="flex items-center gap-3 rounded-xl bg-zinc-900 px-4 py-3">
						<span class="flex flex-1 items-center gap-2 truncate">
							{#if p.bot}<Bot size={16} class="shrink-0 text-zinc-400" aria-label="Bot" />{/if}
							{p.name}
							{#if p.id === lobby.host}
								<Crown size={16} class="shrink-0 text-amber-300" aria-label="Host" />
							{/if}
							{#if p.id === conn.you}<span class="text-sm text-zinc-500">(you)</span>{/if}
						</span>
						{#if isHost && p.id !== conn.you}
							{#if !p.bot}
								<button
									type="button"
									class="flex items-center gap-1 rounded-lg bg-zinc-700 px-2.5 py-1 text-sm hover:bg-zinc-600"
									onclick={() => conn.send({ type: 'transfer_host', player: p.id })}
									title="Make {p.name} the host"
								>
									<Crown size={14} /> <span class="hidden sm:inline">Make host</span>
								</button>
							{/if}
							<button
								type="button"
								class="flex items-center gap-1 rounded-lg bg-zinc-700 px-3 py-1 text-sm hover:bg-red-800"
								onclick={() => conn.send({ type: 'kick', player: p.id })}
							>
								<UserX size={14} /> Kick
							</button>
						{/if}
					</li>
				{/each}
			</ul>
			{#if isHost}
				<button
					type="button"
					class="-mt-3 flex items-center justify-center gap-2 rounded-xl border-2 border-dashed border-zinc-700 px-4 py-2 text-sm text-zinc-300 hover:bg-zinc-900 disabled:cursor-not-allowed disabled:opacity-50"
					disabled={lobby.players.length >= MAX_WITH_BOTS}
					onclick={() => conn.send({ type: 'add_bot' })}
					title={lobby.players.length >= MAX_WITH_BOTS
						? `Bots can only be added while there are fewer than ${MAX_WITH_BOTS} players`
						: 'Add a bot that plays random valid moves'}
				>
					<Bot size={16} /> Add bot
				</button>
			{/if}

			<div class="flex flex-col items-center gap-2">
				<span class="text-sm text-zinc-400">Time per turn</span>
				<div
					class="flex flex-wrap justify-center gap-1 rounded-xl bg-zinc-900 p-1"
					role="radiogroup"
					aria-label="Time per turn"
				>
					{#each TURN_SECONDS as secs (secs)}
						<button
							type="button"
							role="radio"
							aria-checked={lobby.turn_secs === secs}
							disabled={!isHost}
							class={[
								'rounded-lg px-3 py-1.5 text-sm tabular-nums',
								lobby.turn_secs === secs
									? 'bg-amber-300 font-semibold text-zinc-900'
									: 'text-zinc-400',
								isHost && lobby.turn_secs !== secs && 'hover:bg-zinc-700 hover:text-zinc-100'
							]}
							onclick={() => conn.send({ type: 'settings', turn_secs: secs })}
						>
							{timeLabel(secs)}
						</button>
					{/each}
				</div>
				{#if !isHost}<span class="text-xs text-zinc-500">The host picks the time</span>{/if}
			</div>

			<div class="flex flex-wrap items-center justify-center gap-3">
				<button
					type="button"
					class="flex items-center gap-2 rounded-xl bg-zinc-700 px-5 py-3 font-semibold transition hover:bg-zinc-600"
					onclick={() => conn.leave()}
				>
					<LogOut size={18} /> Leave
				</button>
				{#if isHost}
					<button
						type="button"
						class="flex btn-primary items-center gap-2 rounded-xl px-5 py-3"
						disabled={lobby.players.length < 2}
						onclick={() => conn.send({ type: 'start' })}
					>
						<Play size={18} /> Start the game
					</button>
				{:else}
					<span class="text-zinc-400">Waiting for the host to start...</span>
				{/if}
			</div>
		</section>
	</div>
</div>
