<script lang="ts">
	import { REPO } from '#lib/address.ts';
	import Article from '#lib/parts/Article.svelte';
	import Table from '#lib/parts/Table.svelte';
	import { PRIVACY } from '#lib/site.ts';

	const KEPT = [
		{ name: 'Sign-ins and keys', cells: ['The macOS Keychain, under the name davandi'] },
		{ name: 'Posts, approvals, numbers and settings', cells: ['~/Library/Application Support/Davandi/davandi.db'] },
		{ name: 'Pictures and videos for posts', cells: ['The media folder beside that file'] },
		{ name: 'Posts that arrive as files', cells: ['~/Davandi/posts'] },
		{ name: 'Start at login, if you switch it on', cells: ['~/Library/LaunchAgents/com.davandi.app.plist'] },
		{ name: 'The writing skill, if you install it', cells: ['~/.claude/skills/davandi and ~/.agents/skills/davandi'] }
	];
	const SENT = [
		{
			name: 'LinkedIn, Threads, X, Bluesky, Facebook and Instagram',
			cells: ['When you connect an account, when a post is due, and when you look at comments or numbers', 'Your sign-in for that platform and the post itself']
		},
		{
			name: 'Google, for YouTube',
			cells: ['When you connect, when a video is due, and every hour for your channel’s numbers', 'Your sign-in, and the video with its text']
		},
		{ name: 'GitHub, if you add a key', cells: ['Every hour, for the numbers of your repos', 'Your key'] },
		{ name: 'GitHub, for new versions', cells: ['Once a day, unless you switch it off in Settings', 'Only the name of the program'] }
	];
</script>

<Article page={PRIVACY}>
	{#snippet lead()}
		<p>
			Davandi runs on your own Mac. We have no server, so your posts, sign-ins and numbers never come to us. This page says what the program keeps, what it
			sends and to whom, what this website records, and how to delete everything.
		</p>
	{/snippet}

	<p>
		Davandi is made by one person, Ashish Kaloge, and “we” and “us” here mean that person. For any question about this page, write to
		<a href="mailto:ashishkaloge.dev@gmail.com">ashishkaloge.dev@gmail.com</a>.
	</p>

	<h2 id="kept">What the program keeps on your Mac</h2>
	<Table caption="What Davandi keeps and where" first="What" columns={['Where']} rows={KEPT} />
	<p>
		The database isn’t encrypted by Davandi, and the dashboard has no login of its own. Anyone who can use your Mac as you can read both, so lock your Mac and
		don’t run Davandi on a shared one.
	</p>

	<h2 id="sent">What it sends, and to whom</h2>
	<Table caption="What Davandi sends, when and to whom" first="To" columns={['When', 'What']} rows={SENT} />
	<p>
		It sends nothing else. There’s no tracking and there are no crash reports. As with every request on the internet, the company that answers sees your IP
		address, and it handles what it gets under its own policy:
		<a href="https://www.linkedin.com/legal/privacy-policy">LinkedIn</a>,
		<a href="https://www.facebook.com/privacy/policy/">Meta</a> for Threads, Facebook and Instagram,
		<a href="https://x.com/en/privacy">X</a>,
		<a href="https://bsky.social/about/support/privacy-policy">Bluesky</a>,
		<a href="https://policies.google.com/privacy">Google</a> and
		<a href="https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement">GitHub</a>.
	</p>

	<h2 id="agents">Your AI agent</h2>
	<p>
		Claude, Codex or another agent is a separate program from another company. Davandi itself sends nothing to an AI company. But an agent that you connect can
		read your drafts, posts, account names and saved numbers through Davandi, and the comments of accounts that you assign to it. What an agent reads goes to
		the company behind it, under that company’s policy. No agent gets a sign-in or a key.
	</p>

	<h2 id="others">Information about other people</h2>
	<ul>
		<li>
			<strong>Comments</strong> under your posts are read from the platform when you or your agent asks. Davandi doesn’t keep them. It remembers only which
			ones you answered or liked, so that it doesn’t do it twice.
		</li>
		<li>
			<strong>Your GitHub history</strong> holds the public user names of people who starred, forked or worked on your repos. It stays on your Mac.
		</li>
	</ul>

	<h2 id="youtube">YouTube</h2>
	<p>
		Davandi uses YouTube API Services. If you connect YouTube, you agree to <a href="https://www.youtube.com/t/terms">YouTube’s Terms of Service</a>, and
		<a href="https://policies.google.com/privacy">Google’s Privacy Policy</a> applies. Davandi reads the numbers, video titles and comments of your own channel
		and uploads the videos you approved. It keeps the numbers and titles on your Mac and shares them with nobody, except with an agent that you connect.
	</p>
	<p>
		The numbers are deleted when you disconnect YouTube in Davandi, or 30 days after the access has ended. You can end the access at any time on
		<a href="https://security.google.com/settings/security/permissions">Google’s security page</a>.
	</p>

	<h2 id="delete">How to delete everything</h2>
	<p>We hold no copy of your data, so you don’t have to ask us. This removes it from your Mac:</p>
	<ol>
		<li>
			Open each connected platform in Davandi and press <strong>Disconnect</strong>, which deletes its sign-in from the Keychain. For GitHub, press
			<strong>Remove</strong> beside its key.
		</li>
		<li>Switch off <strong>Start at login</strong> under <strong>Settings → General</strong>. Then stop Davandi with Ctrl+C in its Terminal window.</li>
		<li>
			Back up any posts, media and history you want to keep. Move <code>~/Library/Application Support/Davandi</code> and <code>~/Davandi/posts</code> to the Trash.
			Leave the rest of <code>~/Davandi</code> in place. It may contain your source code or other files.
		</li>
		<li>If you installed the writing skill, save any edits, including <code>SKILL.mine.md</code>, before moving the Davandi skill folders listed above to the Trash.</li>
		<li>Remove Davandi from your agent, for example with <code>claude mcp remove davandi</code> or <code>codex mcp remove davandi</code>.</li>
		<li>
			Delete Davandi’s app, token or app password on each platform’s own site. When you disconnect X or YouTube, Davandi asks X or Google to end the access. The
			others have to be ended there.
		</li>
	</ol>
	<p>Posts that are already out stay on their platform until you delete them there.</p>

	<h2 id="website">This website</h2>
	<p>
		These pages have no cookies, no scripts and no visitor statistics. They are hosted on GitHub Pages, and GitHub
		<a href="https://docs.github.com/en/pages/getting-started-with-github-pages/what-is-github-pages#data-collection">records the IP addresses of visitors</a> for
		security. We don’t see them.
	</p>

	<h2 id="contact">If you write to us</h2>
	<p>
		We use your email and its address only to answer you, and delete them if you ask. An issue on GitHub is public, so never put a password, a token or a private
		draft in one.
	</p>

	<h2 id="your-app">If you publish a developer app of your own</h2>
	<p>
		Some platforms ask you for a privacy policy when you publish the developer app that you made for Davandi. That app is yours, so it needs a page of your own.
		This one covers only Davandi and this website.
	</p>

	<h2 id="changes">Changes</h2>
	<p>
		When this page changes, the date at the top changes too. Every earlier version stays readable in
		<a href="{REPO}/commits/main/apps/site/src/routes/privacy/+page.svelte">its history on GitHub</a>.
	</p>
</Article>
