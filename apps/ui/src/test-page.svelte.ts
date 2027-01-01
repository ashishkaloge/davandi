// Stands in for SvelteKit's own `page` in the tests, and tells components when it changes, as the real one does.
export const page = $state<{ url: URL; params: Record<string, string> }>({ url: new URL('http://localhost/'), params: {} });
