<script lang="ts">
	import { RULES, cardSection, type Inline } from '#lib/rulesdoc';
	import { ui } from '#lib/ui.svelte';
	import { tick } from 'svelte';
	import { fly } from 'svelte/transition';
	import { X } from '@lucide/svelte';

	const sections = RULES.filter((b) => b.kind === 'heading' && b.level === 2);
	const cards = [100, ...Array.from({ length: 13 }, (_, i) => i + 1)].map((value) => ({
		label: value === 100 ? 'X' : String(value),
		id: cardSection(value)
	}));

	function jump(id: string | undefined) {
		if (!id) return;
		document.getElementById(`rule-${id}`)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
	}

	function onKey(e: KeyboardEvent) {
		const typing = e.target instanceof HTMLInputElement;
		if (e.key === 'Escape') ui.rulesOpen = false;
		else if (e.key === '?' && !typing) ui.rulesOpen = !ui.rulesOpen;
	}

	$effect(() => {
		if (!ui.rulesOpen || !ui.rulesSection) return;
		const id = ui.rulesSection;
		void tick().then(() => jump(id));
	});
</script>

<svelte:window onkeydown={onKey} />

{#snippet text(inline: Inline)}
	{#each inline as part, i (i)}
		{#if part.bold}<strong class="text-white">{part.text}</strong>{:else}{part.text}{/if}
	{/each}
{/snippet}

{#if ui.rulesOpen}
	<aside
		class="fixed inset-y-0 right-0 z-[75] flex w-[30rem] max-w-full flex-col bg-zinc-900/97 shadow-2xl"
		transition:fly={{ x: 480, duration: 250 }}
		aria-label="Rules"
	>
		<header class="flex flex-col gap-2 border-b border-white/10 p-4">
			<div class="flex items-center justify-between">
				<h2 class="text-xl font-bold">Rules</h2>
				<button
					type="button"
					class="rounded-lg px-2 py-1 hover:bg-white/10"
					onclick={() => (ui.rulesOpen = false)}
					aria-label="Close rules"
				>
					<X size={20} />
				</button>
			</div>
			<nav class="flex flex-wrap gap-1 text-xs">
				{#each sections as s (s.kind === 'heading' ? s.id : '')}
					{#if s.kind === 'heading'}
						<button
							type="button"
							class="rounded bg-white/10 px-2 py-1 hover:bg-white/20"
							onclick={() => jump(s.id)}
						>
							{s.text}
						</button>
					{/if}
				{/each}
			</nav>
			<nav class="flex flex-wrap gap-1 text-xs" aria-label="Cards">
				{#each cards as c (c.label)}
					<button
						type="button"
						class="w-8 rounded bg-amber-300/90 py-1 font-bold text-zinc-900 hover:bg-amber-200"
						onclick={() => jump(c.id)}
					>
						{c.label}
					</button>
				{/each}
			</nav>
		</header>
		<div class="flex-1 overflow-y-auto p-5 text-sm leading-relaxed text-zinc-300">
			{#each RULES as block, i (i)}
				{#if block.kind === 'heading'}
					{#if block.level === 1}
						<!-- The panel has its own title -->
					{:else if block.level === 2}
						<h3
							id="rule-{block.id}"
							class="mt-6 mb-2 scroll-mt-4 text-lg font-bold text-white first:mt-0"
						>
							{block.text}
						</h3>
					{:else}
						<h4 id="rule-{block.id}" class="mt-4 mb-1 scroll-mt-4 font-semibold text-amber-200">
							{block.text}
						</h4>
					{/if}
				{:else if block.kind === 'paragraph'}
					<p class="mb-2">{@render text(block.inline)}</p>
				{:else}
					<ul class="mb-2 flex list-disc flex-col gap-1 pl-5">
						{#each block.items as item, j (j)}
							<li>
								{@render text(item.inline)}
								{#if item.children.length}
									<ul class="mt-1 flex list-[circle] flex-col gap-1 pl-5">
										{#each item.children as child, k (k)}
											<li>{@render text(child)}</li>
										{/each}
									</ul>
								{/if}
							</li>
						{/each}
					</ul>
				{/if}
			{/each}
		</div>
	</aside>
{/if}
