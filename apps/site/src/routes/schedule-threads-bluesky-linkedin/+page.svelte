<script lang="ts">
	import { link, REPO } from '#lib/address.ts';
	import { PLATFORMS } from '#lib/facts.ts';
	import Article from '#lib/parts/Article.svelte';
	import Table from '#lib/parts/Table.svelte';
	import { CHECKED } from '#lib/rivals.ts';
	import type { Question } from '#lib/schema.ts';
	import { BUFFER, MCP, SCHEDULE } from '#lib/site.ts';

	const WAYS = {
		caption: 'Free ways to schedule to Threads, Bluesky and LinkedIn',
		first: 'What',
		columns: ['Buffer, free plan', 'Davandi'],
		rows: [
			{ name: 'Covers all three', cells: ['Yes, they are its 3 free channels', 'Yes'] },
			{ name: 'Waiting posts', cells: ['10 per channel at a time', 'No limit from us'] },
			{ name: 'To start', cells: ['Sign in to each account', 'Install Davandi and make an app for Threads and one for LinkedIn'] },
			{ name: 'When a post is due', cells: ['Your computer can be off', 'Your Mac has to be awake'] },
			{ name: 'A fourth account', cells: ['Needs a paid plan', 'Free too'] },
			{ name: 'AI agents', cells: ['Hosted MCP server', 'MCP server on your Mac, and posts wait for your yes'] }
		]
	};
	const three = ['threads', 'bluesky', 'linkedin'].flatMap((id) => PLATFORMS.filter((p) => p.id === id));
	const LIMITS = {
		caption: 'What Davandi can post to the three',
		first: 'What',
		columns: three.map((p) => p.name),
		rows: [
			{ name: 'Text', cells: three.map((p) => `${p.text.toLocaleString('en-GB')} characters`) },
			{ name: 'Pictures', cells: three.map((p) => p.picture) },
			{ name: 'Video', cells: three.map((p) => p.video) },
			{ name: 'Your own comments below', cells: three.map(() => 'Up to 3') },
			{ name: 'The sign-in lasts', cells: ['60 days, and Davandi renews it', 'Until you take it back', '60 days, then you paste a new one'] }
		]
	};
	const QUESTIONS: Question[] = [
		{
			q: 'Is there a free tool that posts to Threads, Bluesky and LinkedIn together?',
			a: 'Yes. Buffer’s free plan has three channels, which is enough for these three. Davandi is free as well, without a limit on accounts, and posts from your own Mac.'
		},
		{
			q: 'Do I need a developer app to schedule posts?',
			a: 'Not with a hosted tool, because it uses an app of its own. Davandi uses yours, so you make one for Threads and one for LinkedIn. Both are free. Bluesky needs only an app password.'
		},
		{
			q: 'Can an AI agent write and schedule the posts?',
			a: 'Yes. Claude Code, Codex and other agents connect to Davandi’s MCP server, write a version for each platform and schedule them after you say yes.'
		},
		{
			q: 'Can I also schedule to a LinkedIn company Page?',
			a: 'Yes, but LinkedIn first has to approve your developer app for its Community Management API. Your own profile works without that.'
		}
	];
</script>

<Article page={SCHEDULE} questions={QUESTIONS}>
	{#snippet lead()}
		<p>
			Two free ways cover all three: Buffer’s free plan, which has exactly three channels, and Davandi, a free, open source app that posts from your own Mac.
			Buffer is quicker to start. Davandi has no limit on accounts or waiting posts, and your sign-ins stay on your computer.
		</p>
	{/snippet}

	<h2 id="ways">The free ways compared</h2>
	<Table {...WAYS} />
	<p>
		I make Davandi. What this page says about Buffer comes from <a href="https://buffer.com/pricing">its own pages</a>, read on {CHECKED}.
		<a href={link(BUFFER.path)}>Davandi and Buffer in detail</a>
	</p>
	<p>
		For LinkedIn alone you need neither, because it can <a href="https://www.linkedin.com/help/linkedin/answer/a1347212">schedule a post itself</a>, from 10
		minutes to 3 months ahead. I found no scheduler in Bluesky’s own app, and couldn’t confirm one in Threads, so look there first.
	</p>

	<h2 id="connect">Connect the three accounts to Davandi</h2>
	<p>
		<a href="{link('/')}#start">Install Davandi</a> and open it. Each platform has a page there with the same steps and a place to paste. Never put a password or
		token in a chat with an AI agent.
	</p>

	<h3 id="bluesky">Bluesky</h3>
	<ol>
		<li>Open <a href="https://bsky.app/settings/app-passwords">App passwords</a> in Bluesky’s settings and add one. Name it Davandi, and leave access to your direct messages off.</li>
		<li>Copy the password, and paste it in Davandi with your handle.</li>
	</ol>
	<p>It works for accounts on Bluesky’s own server. You can take the password back in the same place at any time.</p>

	<h3 id="threads">Threads</h3>
	<ol>
		<li>Open <a href="https://developers.facebook.com/apps/">your Meta apps</a>, press <strong>Create App</strong> and choose <strong>Access the Threads API</strong>. You can skip the business portfolio.</li>
		<li>Under <strong>Permissions</strong>, include <code>threads_basic</code> and <code>threads_content_publish</code>.</li>
		<li>Under <strong>App roles</strong>, add your own account as a <strong>Threads Tester</strong>.</li>
		<li>Accept it in Threads, under <strong>Settings → Account → Website permissions → Invites</strong>.</li>
		<li>Back in the app, open <strong>Settings</strong> in the same use case, press <strong>Generate Access Token</strong> beside your account and paste the token in Davandi.</li>
	</ol>
	<p>
		If no window opens, your browser has blocked it. Allow pop-ups for that page and press the button again. From 22 March 2027
		<a href="https://developers.facebook.com/documentation/threads/changelog">Meta lets apps work only with public profiles</a> of people aged 18 or over.
	</p>

	<h3 id="linkedin">LinkedIn</h3>
	<ol>
		<li><a href="https://www.linkedin.com/developers/apps/new">Create a LinkedIn app</a>. LinkedIn asks for a Page and a logo, but the posts still go out as you.</li>
		<li>Under <strong>Products</strong>, request <strong>Share on LinkedIn</strong> and <strong>Sign In with LinkedIn using OpenID Connect</strong>.</li>
		<li>Open <a href="https://www.linkedin.com/developers/tools/oauth/token-generator">LinkedIn’s token generator</a>, choose your app, tick <code>openid</code>, <code>profile</code> and <code>w_member_social</code>, and paste the token in Davandi.</li>
	</ol>
	<p>After 60 days you repeat only the last step. Davandi shows when it’s time.</p>
	<p>
		<strong>Read LinkedIn’s rules before you connect.</strong> <a href="https://www.linkedin.com/legal/l/api-terms-of-use">Its API terms</a> say that you may not use
		the API to “automate posting on the LinkedIn Services”. They don’t say whether a post that you read and approved counts. To be on the safe side, schedule your
		LinkedIn posts in LinkedIn itself.
	</p>

	<h2 id="write">Write once and schedule</h2>
	<ol>
		<li>In <strong>Create</strong>, choose an account and press <strong>Add platforms</strong> before you type. All three then share the text and pictures.</li>
		<li>Press <strong>Customise separately</strong> when one of them needs its own version, for example a longer one for LinkedIn.</li>
		<li>Choose a time and schedule them together, or give each its own time.</li>
		<li>Leave your Mac awake with Davandi running until then. A post that is more than 10 minutes late waits for you instead of going out.</li>
	</ol>
	<p>
		A Mac can stay awake with its screen off. On a MacBook, open <strong>System Settings → Battery → Options</strong> and turn on
		<strong>Prevent automatic sleeping on power adapter when the display is off</strong>. Then leave it plugged in with the lid open. On a desktop Mac, the
		setting is under <strong>Energy</strong>.
	</p>
	<Table {...LIMITS} />
	<p>
		Would you rather have an agent write them? <a href={link(MCP.path)}>Connect Claude Code or Codex</a>. Facebook Pages, Instagram, YouTube and X are in
		<a href="{REPO}#connect-a-platform-for-posting">the guide on GitHub</a>.
	</p>
</Article>
