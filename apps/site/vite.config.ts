import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';
import { BASE, ORIGIN } from './src/lib/address.ts';

export default defineConfig({
	// The pages only permit fonts from their own address, including the smallest subsets.
	build: { assetsInlineLimit: (path) => (path.endsWith('.woff2') ? false : undefined) },
	plugins: [
		tailwindcss(),
		sveltekit({
			// Plain files for GitHub Pages. A broken link or a missing heading fails the build.
			adapter: adapter(),
			paths: { origin: ORIGIN, base: BASE, relative: false },
			// The pages have no scripts, no forms and nothing from anywhere else.
			csp: {
				mode: 'hash',
				directives: {
					'default-src': ['none'],
					'img-src': ['self'],
					'font-src': ['self'],
					'style-src': ['self'],
					'base-uri': ['none'],
					'form-action': ['none']
				}
			}
		})
	],
	// The screenshots are the README's own, in docs/.
	server: { fs: { allow: ['../..'] } },
	test: { include: ['src/**/*.test.ts'] }
});
