<script lang="ts">
	import SocialPosts from '#lib/SocialPosts.svelte';
	import SourceInbox from './SourceInbox.svelte';
	import Conversation from './Conversation.svelte';
</script>

<SocialPosts inbox>
	{#snippet sourceInbox(source)}<SourceInbox {source} />{/snippet}
	{#snippet children(post, name)}<Conversation {post} {name} />{/snippet}
</SocialPosts>
