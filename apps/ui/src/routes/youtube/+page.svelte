<script lang="ts">
	import { page } from '$app/state';
	import { Section } from '@davandi/ui/primitives';
	import Beats from '#lib/Beats.svelte';
	import ConnectYouTube from '#lib/ConnectYouTube.svelte';
	import Figures from '#lib/Figures.svelte';
	import Loader from '#lib/Loader.svelte';
	import Opening from '#lib/Opening.svelte';
	import PlatformPosts from '#lib/PlatformPosts.svelte';
	import Ranked from '#lib/Ranked.svelte';
	import VideoList from '#lib/VideoList.svelte';
	import YouTubeConnection from '#lib/YouTubeConnection.svelte';
	import { api } from '#lib/api.ts';
	import { youtubeBars } from '#lib/bars.ts';
	import { youtubeFigures } from '#lib/figures.ts';
	import { trafficName, videoUrl } from '#lib/format.ts';
	import { YOUTUBE } from '#lib/places.ts';
	import { app } from '#lib/state.svelte.ts';

	const load = async () => ({ y: await api.youtube(app.weeks), weeks: app.weeks });
	/** Who comes to connect a channel for uploads finds that first. */
	const uploads = $derived(page.url.searchParams.has('uploads') || page.url.searchParams.has('sign-in'));
</script>

{#if uploads}<PlatformPosts platform="youtube" />{/if}
{#if app.status?.youtube.signed_out && !app.status.youtube.last_sync}
	<YouTubeConnection />
{:else if app.youtube === 'on'}
	<Loader id={`youtube?${app.weeks}`} {load}>
		{#snippet children({ y, weeks })}
			<div class="space-y-9 pt-4">
				<p class="max-w-[34ch] text-news font-medium tracking-[-0.012em] text-balance">{y.channel?.title ?? 'Your channel'}</p>
				<Figures list={youtubeFigures(y)} />
				<Beats
					title={y.months.length ? 'Views per month' : 'Views per day'}
					bars={youtubeBars(y, weeks)}
					unit="views"
					legend
					tall
					missingText="No data"
					empty="YouTube has no numbers for this channel yet. A new day takes it two or three days to count."
				/>
			</div>
			<Section title="Latest videos" note="since they came out">
				<VideoList list={y.latest_videos.slice(0, 12)} />
			</Section>
			<div class="grid items-start gap-x-12 gap-y-10 lg:grid-cols-2">
				<Ranked
					title="Most watched"
					note="views, last 28 days"
					list={y.most_watched_last_28_days.map((t) => ({ id: t.name, name: t.title ?? 'A video that is gone', value: t.views, href: videoUrl(t.name) }))}
					empty="No views in the last 28 days."
				/>
				<Ranked
					title="Viewers came from"
					note="views, last 28 days"
					list={y.viewers_came_from_last_28_days.map((t) => ({ id: t.name, name: trafficName(t.name), value: t.views }))}
					empty="No views in the last 28 days."
				/>
			</div>
			<p class="text-sm text-ink-3">All numbers here come from YouTube. It finishes counting a day two or three days later, on Pacific time, and rounds large subscriber counts.</p>
		{/snippet}
	</Loader>
	<YouTubeConnection />
{:else if !uploads}
	<Opening
		stage={app.youtube}
		place={YOUTUBE}
		reading={{ title: 'Reading your channel', note: 'YouTube keeps every day since the channel began, so your whole history comes in now.' }}
		error={app.status?.youtube.last_error}
	>
		<ConnectYouTube />
	</Opening>
{/if}
{#if !uploads}<PlatformPosts platform="youtube" />{/if}
