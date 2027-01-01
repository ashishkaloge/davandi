<script lang="ts">
	import { link, REPO } from '#lib/address.ts';
	import Article from '#lib/parts/Article.svelte';
	import Table from '#lib/parts/Table.svelte';
	import { CHECKED, WITH_BUFFER } from '#lib/rivals.ts';
	import type { Question } from '#lib/schema.ts';
	import { BUFFER, MCP, POSTIZ, SCHEDULE, TRAFFIC } from '#lib/site.ts';

	const HELP = 'https://support.buffer.com/articles/';
	const QUESTIONS: Question[] = [
		{
			q: 'Is there a free, open source alternative to Buffer?',
			a: 'Yes, several. Davandi, pendpost and Dandipost run on your own Mac without a server. Postiz and Mixpost Lite run on a server of your own. All of them are free to use, and they suit different people.'
		},
		{
			q: 'Is Buffer free?',
			a: 'Buffer has a free plan for one person, with 3 channels and up to 10 waiting posts in each. A place opens again when a post goes out. Paid plans start at $5 a month for each channel when billed yearly.'
		},
		{
			q: 'Is Buffer open source?',
			a: 'The scheduler isn’t. Buffer shares many libraries and sample apps on GitHub, but we found no code of the scheduler itself among them.'
		},
		{
			q: 'Can I schedule posts for free without a limit on their number?',
			a: 'With Davandi, yes, as far as we are concerned. We set no limit on your own posts, because they go out from your Mac and cost us nothing. Each platform still has its own daily limits, and X charges your developer app for each post.'
		},
		{
			q: 'Can Davandi import my posts from Buffer?',
			a: 'No. Let the posts that wait in Buffer go out there, and plan the new ones in Davandi.'
		}
	];
</script>

<Article page={BUFFER} questions={QUESTIONS}>
	{#snippet lead()}
		<p>
			Davandi is a free, open source social media scheduler that runs on your own Mac. Buffer, the social media scheduler, runs in the cloud and has a free plan
			for three channels. Choose Davandi if you want no monthly price, your own keys and an AI agent that waits for your yes. Choose Buffer if posts have to go
			out while your computer is off.
		</p>
	{/snippet}

	<h2 id="compare">Davandi and Buffer side by side</h2>
	<Table {...WITH_BUFFER} />
	<p>
		I make Davandi, so read this page with that in mind. What it says about Buffer comes from Buffer’s own pages, read on {CHECKED}:
		<a href="https://buffer.com/pricing">plans and prices</a>, <a href="{HELP}supported-channels-LM3P7Y4zsp">networks</a>,
		<a href="https://buffer.com/mcp">the MCP server</a>, <a href="{HELP}managing-and-approving-draft-posts-57li7M8tDA">approval</a> and
		<a href="{HELP}where-does-buffer-publish-my-post-from-and-which-regions-will-see-it-gmMvh4C3KX">where it posts from</a>. On that day, YouTube Shorts on the free
		plan were only reminders on your phone, because of <a href="{HELP}temporary-youtube-shorts-limits-Ao73PFhXaG">a temporary limit</a>.
	</p>

	<h2 id="buffer">When Buffer is the better choice</h2>
	<ul>
		<li><strong>Your computer is often off or asleep</strong> when a post is due. Buffer posts from its own servers.</li>
		<li><strong>You want to start in a few minutes</strong>, or you use Windows or a phone. Davandi works only on a Mac, and you build it first.</li>
		<li><strong>You need pictures on X, or video on LinkedIn, Threads, Bluesky or X.</strong> Davandi doesn’t post those yet.</li>
		<li><strong>You need Pinterest, TikTok, Mastodon, Google Business Profile or Substack.</strong></li>
		<li><strong>You work as a team.</strong> Buffer’s Team plan has roles and approval. Davandi is made for one person.</li>
	</ul>

	<h2 id="davandi">When Davandi is the better choice</h2>
	<ul>
		<li><strong>You have more than three accounts</strong> and don’t want to pay for each one.</li>
		<li>
			<strong>You want an AI agent to write, and its posts to wait for you.</strong> Claude Code and Codex connect to
			<a href={link(MCP.path)}>Davandi’s MCP server</a>, and each post they plan needs your yes. With one switch, only a yes in Davandi itself counts.
		</li>
		<li><strong>You want to keep the access to your accounts yourself.</strong> Davandi uses your own developer apps and your Mac’s Keychain.</li>
		<li><strong>You want code that you can read, change and keep.</strong></li>
		<li>
			<strong>You write about your own open source work.</strong> Davandi also <a href={link(TRAFFIC.path)}>keeps your GitHub views and clones</a> beyond GitHub’s 14
			days.
		</li>
	</ul>

	<h2 id="both">Using both, with X on Buffer</h2>
	<p>
		X charges your own developer app for each post, and more for one with a link. On Buffer, X is one of your channels and costs nothing extra, even on the free
		plan. So a cheap setup is to keep X on Buffer’s free plan and send the rest from your Mac.
	</p>
	<p>
		The two don’t talk to each other. You write all versions of a post in Davandi, press <strong>Copy text</strong> on the one for X, and paste it into Buffer.
	</p>

	<h2 id="move">Moving from Buffer to Davandi</h2>
	<ol>
		<li>Keep Buffer as it is. Davandi can’t take over its queue, so the posts that wait there should go out there.</li>
		<li><a href="{link('/')}#start">Build Davandi</a> and connect one account. Bluesky is the quickest, because it needs only an app password.</li>
		<li>Plan nothing new for that account in Buffer, so that no post goes out twice.</li>
		<li>Send one post from Davandi and look at it on the platform. Then <a href={link(SCHEDULE.path)}>connect the next account</a>.</li>
		<li>When a queue in Buffer is empty, disconnect that account there.</li>
	</ol>

	<h2 id="others">Other free alternatives to Buffer</h2>
	<ul>
		<li>
			<strong>Postiz</strong> is open source and free on a server of your own. It supports many more networks than Davandi.
			<a href={link(POSTIZ.path)}>Davandi and Postiz compared</a>
		</li>
		<li>
			<strong>pendpost, Dandipost, Myna and others</strong> are open source too, and run on a Mac or on a server of your own.
			<a href="{link(POSTIZ.path)}#others">All of them in one table</a>
		</li>
		<li>
			<strong>Publer</strong> is hosted. Its free plan has 3 accounts without X, and 10 waiting posts for each.
			<a href="https://publer.com/help/en/article/what-is-included-in-publer-free-dliovh/">Publer’s free plan</a>
		</li>
		<li>
			<strong>Typefully</strong> is hosted and made for text posts and threads. Its free plan has 10 posts a month. <a href="https://typefully.com/pricing">Typefully’s plans</a>
		</li>
		<li>
			<strong>Metricool</strong> is hosted and also shows analytics. Its free plan has one brand and 20 posts a month, without LinkedIn and X.
			<a href="https://metricool.com/pricing/">Metricool’s plans</a>
		</li>
	</ul>
	<p>“Waiting” counts the posts in the queue at one time, and a place opens again after each post. “A month” counts everything you plan in that month.</p>
	<p>
		Something here is wrong or out of date? <a href="{REPO}/issues">Tell us on GitHub</a>, and we’ll correct it.
	</p>
</Article>
