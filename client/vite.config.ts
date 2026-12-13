import tailwindcss from '@tailwindcss/vite';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

// GitHub Pages serves project sites under /<repository>/; the deploy workflow passes that in.
const base = (process.env.BASE_PATH ?? '').replace(/\/$/, '') as '' | `/${string}`;

export default defineConfig({
	// rules.md lives in the project root, one level up.
	server: { fs: { allow: ['..'] } },
	plugins: [
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			// A plain static site: index.html plus assets in build/. The 404 page is the same
			// app, so any path still opens the game.
			adapter: adapter({ fallback: '404.html' }),
			paths: { base }
		})
	]
});
