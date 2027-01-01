<script lang="ts">
	import SocialPosts from '#lib/SocialPosts.svelte';
	import Performance from './Performance.svelte';
	import Insights from './Insights.svelte';
</script>

<SocialPosts>
	{#snippet performance(platform, account, refresh, entries, name)}
		<Performance {platform} {account} {refresh} {entries} {name} />
	{/snippet}
	{#snippet children(post, _name, onupdate)}<Insights {post} {onupdate} />{/snippet}
</SocialPosts>
