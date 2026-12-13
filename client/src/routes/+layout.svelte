<script lang="ts">
	import './layout.css';
	import favicon from '#lib/assets/favicon.svg';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

<div class={['bg-zinc-800 text-zinc-100', 'w-full', 'h-dvh overflow-hidden']}>
	{@render children()}
</div>
