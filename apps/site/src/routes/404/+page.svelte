<script lang="ts">
	import { Button, Drum } from '@davandi/ui/primitives';
	import { link, REPO } from '#lib/address.ts';
</script>

<svelte:head>
	<title>Page not found | Davandi</title>
	<meta name="robots" content="noindex" />
</svelte:head>

<div class="mx-auto max-w-184 px-5 pt-16 md:pt-24">
	<Drum class="w-40" />
	<h1 class="mt-8 text-hero font-semibold">This page isn’t here</h1>
	<p class="mt-5 text-lg text-ink-2">The address may have changed or has a small mistake in it.</p>
	<div class="mt-8 flex flex-wrap gap-3">
		<Button variant="main" href={link('/')}>Go to Davandi’s home page</Button>
		<Button href={REPO}>Look on GitHub</Button>
	</div>
</div>
