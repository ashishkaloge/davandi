<script lang="ts">
	import { link, REPO } from '#lib/address.ts';
	import Article from '#lib/parts/Article.svelte';
	import Table from '#lib/parts/Table.svelte';
	import { CHECKED, OPEN_SOURCE, WITH_POSTIZ } from '#lib/rivals.ts';
	import type { Question } from '#lib/schema.ts';
	import { BUFFER, MCP, POSTIZ, SCHEDULE, TRAFFIC } from '#lib/site.ts';

	const DOCS = 'https://docs.postiz.com/';
	const QUESTIONS: Question[] = [
		{
			q: 'Is Postiz free?',
			a: 'On your own server, yes. The code is open under the AGPL-3.0 and you pay only for the server and for any AI keys. Postiz Cloud has no free plan. It starts at $29 a month after a trial of 7 days that asks for a card.'
		},
		{
			q: 'Can I use Postiz without a server?',
			a: 'Yes, as Postiz Cloud, which is paid. If you want a free tool without a server and have a Mac, Davandi is one program for seven platforms.'
		},
		{
			q: 'Can Postiz run on a Mac?',
			a: 'It can run in Docker, but its guide is written for a server. Posts would go out only while your Mac and Docker are running, and some networks, such as TikTok and Instagram, have to reach your pictures at a public web address.'
		},
		{
			q: 'Does Postiz wait for my approval before an AI agent publishes?',
			a: 'Not by itself. Its MCP server lets an agent save a draft, schedule a post or publish at once, and whether you are asked first depends on your AI app. Postiz’s own guide says that nothing in it blocks a post that isn’t approved. In Davandi, an agent’s post waits for your yes.'
		},
		{
			q: 'Can Davandi import my posts from Postiz?',
			a: 'No. Let the posts that are scheduled in Postiz go out there, and plan the new ones in Davandi.'
		}
	];
</script>

<Article page={POSTIZ} questions={QUESTIONS}>
	{#snippet lead()}
		<p>
			Davandi is a free, open source alternative to Postiz for people who have a Mac and don’t want to run a server. Postiz, the open source social media
			scheduler, supports far more networks and posts while your computer is off. Hosting it yourself takes Docker with three other services, and its cloud
			starts at $29 a month.
		</p>
	{/snippet}

	<h2 id="compare">Davandi and Postiz side by side</h2>
	<Table {...WITH_POSTIZ} />
	<p>
		I make Davandi, so read this page with that in mind. What it says about Postiz comes from its own guides, read on {CHECKED}:
		<a href="{DOCS}self-host/installation/system-requirements">what a server needs</a>, <a href="{DOCS}cloud/plans">cloud plans</a>,
		<a href="{DOCS}general/platforms/overview">networks</a>, <a href="{DOCS}self-host/providers/overview">developer apps</a>,
		<a href="{DOCS}mcp/introduction">the MCP server</a> and <a href="{DOCS}general/approvals">approval</a>.
	</p>

	<h2 id="postiz">When Postiz is the better choice</h2>
	<ul>
		<li><strong>You need TikTok, Pinterest, Reddit, Mastodon, Discord, Slack or Telegram.</strong> Davandi has none of them.</li>
		<li><strong>Your posts have to go out while your computer is off.</strong></li>
		<li><strong>You work with a team or with clients.</strong> Postiz has roles, and a preview link where a client can comment without an account.</li>
		<li><strong>You don’t use a Mac</strong>, or you want an app for Android.</li>
		<li><strong>You already run Docker on a server</strong> and don’t mind one more service to look after.</li>
	</ul>

	<h2 id="davandi">When Davandi is the better choice</h2>
	<ul>
		<li>
			<strong>You have a Mac and no server.</strong> Davandi is one program with its database in one file. There’s no Docker, no domain and nothing to keep
			open to the internet.
		</li>
		<li>
			<strong>You want an AI agent to write, and its posts to wait for you.</strong> Claude Code and Codex connect to
			<a href={link(MCP.path)}>Davandi’s MCP server</a>, and each post they plan needs your yes. With one switch, only a yes in Davandi itself counts.
		</li>
		<li><strong>You want your sign-ins in the macOS Keychain</strong>, on your own computer.</li>
		<li>
			<strong>You write about your own open source work.</strong> Davandi also <a href={link(TRAFFIC.path)}>keeps your GitHub views and clones</a> beyond GitHub’s 14
			days.
		</li>
	</ul>

	<h2 id="same">What is the same</h2>
	<p>
		Both are free software under the AGPL-3.0, and both use the official APIs of the platforms. When you host Postiz yourself, you register your own developer
		apps for most networks, as with Davandi. X then charges your app for each post in both. Only Bluesky and a few others work without an app.
		<a href={link(SCHEDULE.path)}>How to connect Bluesky, Threads and LinkedIn</a>
	</p>

	<h2 id="others">Other open source schedulers</h2>
	<p>Davandi isn’t alone in this. These projects are free to run yourself, and some of them have a ready app for the Mac, which Davandi doesn’t have yet.</p>
	<Table {...OPEN_SOURCE} />
	<p>
		This is what each project says about itself, read on {CHECKED} without trying the apps:
		<a href="https://github.com/pendpost/pendpost">pendpost</a>, <a href="https://github.com/trongawesome/dandipost">Dandipost</a>,
		<a href="https://github.com/ciranda-dev/myna">Myna</a>, <a href="https://github.com/Neforuss/NEFORUM">NEFORUM</a>,
		<a href="https://github.com/staqly/staqly">Staqly</a>, <a href="https://github.com/gitroomhq/postiz-app">Postiz</a> and
		<a href="https://mixpost.app/self-hosted">Mixpost</a>. Some of them are as new as Davandi, so look at their pages before you decide. Mixpost Pro, for $299
		once, adds LinkedIn, Threads, Instagram and YouTube, and can hold posts until another person in your team approves them.
	</p>
	<p>Buffer isn’t open source, but it has a free plan for three channels. <a href={link(BUFFER.path)}>Davandi and Buffer compared</a></p>
	<p>
		Something here is wrong or out of date? <a href="{REPO}/issues">Tell us on GitHub</a>, and we’ll correct it.
	</p>
</Article>
