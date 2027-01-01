<script lang="ts">
	import { BASE, ORIGIN } from '../address.ts';
	import { jsonLd, type Question } from '../schema.ts';
	import type { Page } from '../site.ts';

	/** Everything a search engine or a link preview reads about a page. */
	let { page, questions }: { page: Page; questions?: Question[] } = $props();
	const url = $derived(ORIGIN + BASE + page.path);
	const picture = `${ORIGIN}${BASE}/share.png`;
</script>

<svelte:head>
	<title>{page.title}</title>
	<meta name="description" content={page.description} />
	<link rel="canonical" href={url} />
	<meta name="robots" content="max-image-preview:large, max-snippet:-1" />
	<meta property="og:site_name" content="Davandi" />
	<meta property="og:type" content={page.article ? 'article' : 'website'} />
	<meta property="og:title" content={page.title} />
	<meta property="og:description" content={page.description} />
	<meta property="og:url" content={url} />
	<meta property="og:image" content={picture} />
	<meta property="og:image:width" content="1280" />
	<meta property="og:image:height" content="640" />
	<meta property="og:image:alt" content="Davandi, a free and open source social media scheduler for your Mac, with its brass drum" />
	<meta name="twitter:card" content="summary_large_image" />
	{#if page.article}<meta property="article:modified_time" content={page.updated} />{/if}
	{@html jsonLd(page, questions)}
</svelte:head>
