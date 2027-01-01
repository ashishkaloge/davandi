<script lang="ts">
	import type { Question } from '../schema.ts';

	/** Questions with their full answers in view, the same texts that the page's JSON-LD holds. */
	let { questions }: { questions: Question[] } = $props();
</script>

<section aria-labelledby="questions">
	<h2 id="questions">Questions</h2>
	{#each questions as { q, a } (q)}
		<h3>{q}</h3>
		<p>{a}</p>
	{/each}
</section>
