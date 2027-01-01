import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';

export default defineConfig(({ mode }) => ({
	// The dashboard only permits same-origin fonts, including the smallest subsets.
	build: { assetsInlineLimit: (path) => path.endsWith('.woff2') ? false : undefined },
	plugins: [
		tailwindcss(),
		sveltekit({
			// A static build only. The Rust program serves it and does all the server work.
			adapter: adapter({ fallback: 'index.html' }),
			csp: {
				mode: 'hash',
				directives: {
					'default-src': ['self'],
					'img-src': ['self', 'data:'],
					// Charts place their marks with inline styles.
					'style-src': ['self', 'unsafe-inline'],
					'object-src': ['none'],
					'base-uri': ['self'],
					'form-action': ['self']
				}
			}
		})
	],
	// Svelte's browser build, so that tests draw pages the way a browser does.
	resolve: mode === 'test' ? { conditions: ['browser'] } : undefined,
	test: { environment: 'jsdom', css: true, include: ['src/**/*.test.ts'] },
	// For `npm run dev`, with Davandi running beside it.
	server: { proxy: { '/api': { target: 'http://localhost:4747', changeOrigin: true } } }
}));
