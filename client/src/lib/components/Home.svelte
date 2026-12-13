<script lang="ts">
	import Card from '#c/Card.svelte';
	import { conn } from '#lib/net.svelte';
	import { page } from '$app/state';
	import { ArrowLeft, LogIn, Plus } from '@lucide/svelte';
	import { onMount, tick } from 'svelte';

	type Step = 'start' | 'checking' | 'name';
	let step = $state<Step>('start');
	let mode = $state<'create' | 'join'>('create');
	let code = $state('');
	let name = $state(localStorage.getItem('cards-name') ?? '');
	let nameInput = $state<HTMLInputElement>();
	let validName = $derived(name.trim().length > 0 && name.trim().length <= 20);

	async function askName(next: 'create' | 'join') {
		mode = next;
		step = 'name';
		await tick();
		nameInput?.focus();
		nameInput?.select();
	}

	async function checkCode(e?: SubmitEvent) {
		e?.preventDefault();
		const wanted = code.trim().toUpperCase();
		if (wanted.length !== 6) return;
		code = wanted;
		step = 'checking';
		if (await conn.check(wanted)) await askName('join');
		else step = 'start';
	}

	function submitName(e: SubmitEvent) {
		e.preventDefault();
		if (!validName) return;
		localStorage.setItem('cards-name', name.trim());
		if (mode === 'create') conn.send({ type: 'create', name: name.trim() });
		else conn.send({ type: 'join', code, name: name.trim() });
	}

	// Opened through an invite link: check the code right away (once connected).
	const invite = conn.inviteUsed
		? null
		: (page.url.searchParams.get('invite')?.toUpperCase() ?? null);
	let inviteChecked = false;
	onMount(() => {
		if (invite) code = invite;
	});
	$effect(() => {
		if (invite && conn.online && !inviteChecked && !localStorage.getItem('cards-token')) {
			inviteChecked = true;
			conn.inviteUsed = true;
			void checkCode();
		}
	});

	const showcase = [
		{ id: 1, color: 1, value: 7 },
		{ id: 2, color: 2, value: 3 },
		{ id: 3, color: 0, value: 100 },
		{ id: 4, color: 3, value: 12 },
		{ id: 5, color: 4, value: 10 }
	];
</script>

<div class="flex h-full flex-col items-center justify-center gap-8 overflow-y-auto p-6 sm:gap-10">
	<div class="flex shrink-0 -space-x-8 sm:-space-x-6">
		{#each showcase as card, i (card.id)}
			<div style:transform="rotate({(i - 2) * 10}deg) translateY({Math.abs(i - 2) * 8}px)">
				<Card {card} size="lg" />
			</div>
		{/each}
	</div>

	<div class="flex w-full max-w-sm flex-col gap-4">
		{#if step === 'name'}
			<form class="flex flex-col gap-3" onsubmit={submitName}>
				<label class="flex flex-col gap-1">
					<span class="text-sm text-zinc-400">
						{mode === 'join' ? `Joining lobby ${code}. What's your name?` : "What's your name?"}
					</span>
					<input
						bind:this={nameInput}
						bind:value={name}
						maxlength="20"
						autocomplete="nickname"
						class="rounded-xl bg-zinc-900 px-4 py-3 text-lg outline-none focus:ring-2 focus:ring-amber-300"
						placeholder="Name"
					/>
				</label>
				<button
					type="submit"
					class="flex btn-primary items-center justify-center gap-2 rounded-xl px-4 py-3"
					disabled={!validName || !conn.online}
				>
					{#if mode === 'join'}
						<LogIn size={18} /> Join the lobby
					{:else}
						<Plus size={18} /> Create the lobby
					{/if}
				</button>
				<button
					type="button"
					class="flex items-center justify-center gap-1 text-sm text-zinc-400 hover:text-zinc-200"
					onclick={() => (step = 'start')}
				>
					<ArrowLeft size={16} /> Back
				</button>
			</form>
		{:else}
			<button
				type="button"
				class="flex btn-primary items-center justify-center gap-2 rounded-xl px-4 py-3"
				disabled={!conn.online}
				onclick={() => askName('create')}
			>
				<Plus size={18} /> Create a lobby
			</button>
			<div class="flex items-center gap-3 text-xs text-zinc-500">
				<span class="h-px flex-1 bg-zinc-700"></span>or join one<span
					class="h-px flex-1 bg-zinc-700"
				></span>
			</div>
			<form class="flex gap-2" onsubmit={checkCode}>
				<input
					bind:value={code}
					maxlength="6"
					autocapitalize="characters"
					autocomplete="off"
					spellcheck="false"
					class="min-w-0 flex-1 rounded-xl bg-zinc-900 px-4 py-3 text-lg tracking-[0.3em] uppercase outline-none focus:ring-2 focus:ring-amber-300"
					placeholder="CODE"
					aria-label="Invite code"
				/>
				<button
					type="submit"
					class="flex items-center gap-2 rounded-xl bg-zinc-700 px-5 py-3 font-semibold transition hover:bg-zinc-600 disabled:opacity-40"
					disabled={code.trim().length !== 6 || !conn.online || step === 'checking'}
				>
					<LogIn size={18} />
					{step === 'checking' ? 'Checking...' : 'Join'}
				</button>
			</form>
		{/if}
		{#if !conn.online}
			<p class="text-center text-sm text-zinc-400">Connecting to the server...</p>
		{/if}
	</div>
</div>
