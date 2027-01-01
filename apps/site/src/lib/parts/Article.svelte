<script lang="ts">
	import type { Snippet } from 'svelte';
	import { link } from '../address.ts';
	import type { Question } from '../schema.ts';
	import type { Page } from '../site.ts';
	import Head from './Head.svelte';
	import Questions from './Questions.svelte';

	/** A page with a text: its place in the site, heading, date, the text and its questions. */
	let { page, lead, questions = [], children }: { page: Page; /** The answer in short, right below the heading */ lead: Snippet; questions?: Question[]; children: Snippet } = $props();
	const day = $derived(new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' }).format(new Date(page.updated)));
</script>

<Head {page} {questions} />

<article class="mx-auto max-w-184 px-5 pt-8 md:pt-14">
	<nav class="text-sm text-ink-3" aria-label="Breadcrumb">
		<ol class="flex flex-wrap gap-x-2">
			<li><a class="underline-offset-3 hover:text-ink hover:underline" href={link('/')}>Davandi</a></li>
			<li aria-hidden="true">/</li>
			<li aria-current="page">{page.name}</li>
		</ol>
	</nav>
	<h1 class="mt-4 text-hero font-semibold">{page.heading}</h1>
	<div class="prose mt-5 text-lg text-ink-2">{@render lead()}</div>
	<p class="mt-5 text-sm text-ink-3">By Ashish Kaloge, who makes Davandi. Updated <time datetime={page.updated}>{day}</time>.</p>
	<div class="prose mt-10">
		{@render children()}
		{#if questions.length}<Questions {questions} />{/if}
	</div>
</article>
