<script lang="ts">
	import { BlueskyIcon, FacebookIcon, InstagramIcon, LinkedInIcon, ThreadsIcon, XIcon, YouTubeIcon } from '@davandi/ui/icons';
	import { Button, Drum, Stage } from '@davandi/ui/primitives';
	import analytics from '../../../../docs/analytics.webp';
	import approve from '../../../../docs/approve.webp';
	import { link, REPO } from '#lib/address.ts';
	import { PLATFORMS } from '#lib/facts.ts';
	import Head from '#lib/parts/Head.svelte';
	import Questions from '#lib/parts/Questions.svelte';
	import Table from '#lib/parts/Table.svelte';
	import { AT_A_GLANCE } from '#lib/rivals.ts';
	import type { Question } from '#lib/schema.ts';
	import { BUFFER, HOME, MCP, POSTIZ, PRIVACY, SCHEDULE, TRAFFIC } from '#lib/site.ts';

	const ICONS = [
		{ name: 'LinkedIn', Icon: LinkedInIcon },
		{ name: 'Threads', Icon: ThreadsIcon },
		{ name: 'Bluesky', Icon: BlueskyIcon },
		{ name: 'X', Icon: XIcon },
		{ name: 'Facebook Pages', Icon: FacebookIcon },
		{ name: 'Instagram', Icon: InstagramIcon },
		{ name: 'YouTube', Icon: YouTubeIcon }
	];
	const STEPS = [
		{ name: 'Write', text: 'Ask Claude Code, Codex or another AI agent for a post, or write it yourself. Every platform gets a version of its own, within its own limits.' },
		{ name: 'Approve', text: 'You see each post in full, with its account and time, and say yes. If anything in it changes later, Davandi asks you again.' },
		{ name: 'Send', text: 'At the time you chose, Davandi sends it from your Mac through the platform’s official API. Your sign-ins stay in the macOS Keychain.' }
	];
	const QUESTIONS: Question[] = [
		{
			q: 'Is Davandi really free?',
			a: 'Yes. Davandi has no price, no trial and no account with us, and its code is open under the AGPL-3.0 licence. Two things outside it can cost money: X charges your own developer app for each post, and your AI agent may need a plan of its own.'
		},
		{
			q: 'Does my Mac have to be on?',
			a: 'Yes. Davandi sends from your Mac, so it has to be awake with Davandi running at the time of the post. It can start by itself when you log in. A post that is more than 10 minutes late is marked as missed, and you decide what happens to it.'
		},
		{
			q: 'Can the AI post something I haven’t approved?',
			a: 'An agent’s post waits until you say yes, in the chat or in Davandi. A yes in the chat is what the agent reports, with your words, and Davandi can’t check it. If you don’t want to rely on that, switch on “Approve every post in Davandi”, and then only a yes in Davandi itself counts.'
		},
		{
			q: 'Which AI agents can I use?',
			a: 'Claude Code and Codex, and other agents that can start a local MCP server. Davandi has a ready connection line for Gemini CLI, GitHub Copilot CLI, Grok, Antigravity and OpenCode, and a button for Cursor. You can also use Davandi without any AI.'
		},
		{
			q: 'Is there a download?',
			a: 'Not yet. You build Davandi once with Rust and Node, and the result is one program. The source code on GitHub is its only home, so don’t trust a download from anywhere else.'
		},
		{
			q: 'Does it work on Windows or Linux?',
			a: 'Posting works on a Mac only. On Linux, Davandi can keep drafts and your GitHub numbers. Windows isn’t supported.'
		},
		{
			q: 'Can I use it for more than one brand?',
			a: 'Yes. Connect several accounts, also on the same platform, and give each one its brand. You then choose the brand you’re posting as, and Davandi says so when a post would go out from another brand’s account.'
		}
	];
</script>

<Head page={HOME} questions={QUESTIONS} />

<div class="px-2 md:px-4">
	<Stage id="davandi" class="rounded-[1.75rem]">
		<div class="mx-auto grid max-w-300 gap-x-10 px-5 pt-12 pb-44 md:px-8 md:pt-20 md:pb-72 lg:grid-cols-[minmax(0,1fr)_21rem] lg:px-5">
			<div>
				<h1 class="max-w-192 text-hero font-semibold">{HOME.heading}</h1>
				<p class="mt-6 max-w-160 text-xl/relaxed text-ink-2">
					Claude, Codex or you write the posts. You say yes to each one, and Davandi sends it at its time from your own computer. No
					subscription, no account with us and no server to run.
				</p>
				<div class="mt-8 flex flex-wrap gap-3">
					<Button variant="main" href="#start" class="min-h-12 px-5 text-lg">Get Davandi</Button>
					<Button href="#compare" class="min-h-12 px-5 text-lg">See how it compares</Button>
				</div>
				<ul class="mt-10 flex flex-wrap gap-x-5 gap-y-2.5 text-ink-2" aria-label="Where Davandi posts">
					{#each ICONS as { name, Icon } (name)}
						<li class="flex items-center gap-2"><Icon class="filled" aria-hidden="true" />{name}</li>
					{/each}
				</ul>
			</div>
			<Drum class="w-full self-start max-lg:hidden" />
		</div>
	</Stage>
	<figure class="relative mx-auto -mt-32 max-w-280 px-3 md:-mt-56 md:px-6">
		<img
			class="h-auto w-full rounded-large shadow-float max-sm:aspect-9/10 max-sm:object-cover max-sm:object-[73%_0]"
			src={approve}
			width="1920"
			height="1290"
			fetchpriority="high"
			alt="Davandi’s Approve page. Claude wrote five posts for LinkedIn, Threads, Bluesky and Facebook, each with its account and time, and they wait for a yes."
		/>
		<figcaption class="mt-3 text-center text-sm text-ink-3">Five posts by Claude wait for a yes. Every account in these pictures is made up.</figcaption>
	</figure>
</div>

<div class="mx-auto max-w-240 px-5">
	<section class="mt-20 md:mt-28" aria-labelledby="how">
		<h2 id="how" class="text-head font-semibold">How it works</h2>
		<ol class="mt-8 grid gap-8 md:grid-cols-3" role="list">
			{#each STEPS as step, i (step.name)}
				<li>
					<span class="flex size-8 items-center justify-center rounded-full bg-beat font-semibold text-on-beat" aria-hidden="true">{i + 1}</span>
					<h3 class="mt-4 text-xl font-semibold">{step.name}</h3>
					<p class="mt-1.5 text-ink-2">{step.text}</p>
				</li>
			{/each}
		</ol>
		<p class="mt-8 text-ink-2">
			The connection for agents is an MCP server on your own Mac. <a class="text-accent underline underline-offset-3" href={link(MCP.path)}>See what an agent can do with it</a>.
		</p>
	</section>

	<section class="mt-20 md:mt-28" aria-labelledby="platforms">
		<h2 id="platforms" class="text-head font-semibold">What it posts, and where</h2>
		<p class="mt-3 mb-8 max-w-184 text-ink-2">
			Everywhere except YouTube, a post can carry up to three comments of your own, if the platform lets your app comment. LinkedIn means your
			profile and the company Pages you manage. Instagram needs a Business or Creator account, and on Facebook it’s Pages only, because Facebook
			lets no app post to a personal profile.
		</p>
		<Table
			caption="What Davandi posts to each platform"
			first="Platform"
			columns={['Text', 'Pictures', 'Video', 'What you get back']}
			rows={PLATFORMS.map((p) => ({
				name: p.name,
				cells: [p.id === 'youtube' ? `${p.text.toLocaleString('en')} bytes` : `${p.text.toLocaleString('en')} characters`, p.picture, p.video, p.back]
			}))}
		/>
	</section>

	<section class="prose mt-20 md:mt-28" aria-labelledby="know">
		<h2 id="know">What you should know first</h2>
		<ul class="max-w-184 text-ink-2">
			<li><strong>Your Mac has to be awake</strong> with Davandi running when a post is due. Nothing of it runs on a server.</li>
			<li><strong>There’s no ready download yet.</strong> You build it once with Rust and Node.</li>
			<li><strong>You connect through your own developer apps.</strong> Bluesky needs only an app password. The others ask you to make a free app on their site first, and Davandi shows each step.</li>
			<li><strong>X isn’t free.</strong> X charges your app for each post, and more for one with a link.</li>
			<li><strong>It’s made for one person.</strong> It has no team sign-in and no phone app.</li>
		</ul>
	</section>

	<section class="mt-20 md:mt-28" aria-labelledby="compare">
		<h2 id="compare" class="text-head font-semibold">How it compares</h2>
		<p class="mt-3 mb-8 max-w-184 text-ink-2">
			Three well-known schedulers you can start with for free, next to Davandi. The facts are from each maker’s own pages, read on 1 January 2027.
		</p>
		<Table {...AT_A_GLANCE} />
		<div class="prose mt-8 max-w-184 text-ink-2">
			<p>
				<strong>Choose Buffer</strong> if you want posts to go out while your computer is off, a phone app or a team.
				<a href={link(BUFFER.path)}>Davandi and Buffer in detail</a>
			</p>
			<p>
				<strong>Choose Postiz</strong> if you have a server, or need TikTok, Pinterest, Reddit or Mastodon.
				<a href={link(POSTIZ.path)}>Davandi and Postiz in detail</a>
			</p>
			<p>
				<strong>Choose Davandi</strong> if you’re one person with a Mac who wants an AI agent to draft, a yes before each post, and no
				server or monthly price.
			</p>
			<p>
				Other open source schedulers run on a Mac too, and some have a ready app. <a href="{link(POSTIZ.path)}#others">See them side by side</a>
			</p>
		</div>
	</section>

	<section class="mt-20 grid items-center gap-8 md:mt-28 lg:grid-cols-2" aria-labelledby="numbers">
		<div>
			<h2 id="numbers" class="text-head font-semibold">It also keeps your GitHub traffic</h2>
			<p class="mt-3 text-ink-2">
				GitHub shows who viewed and cloned your repos for the last 14 days only. Davandi reads the numbers every hour while it runs and keeps
				them on your Mac, next to your YouTube channel and your posts. Your agents can read the same numbers.
			</p>
			<p class="mt-3"><a class="text-accent underline underline-offset-3" href={link(TRAFFIC.path)}>How to keep GitHub traffic, with and without Davandi</a></p>
		</div>
		<img
			class="h-auto w-full rounded-large shadow-float"
			src={analytics}
			width="1280"
			height="900"
			loading="lazy"
			alt="Davandi’s Analytics page with the latest numbers of LinkedIn, Bluesky, X, Threads, GitHub and YouTube accounts, and a list of published posts."
		/>
	</section>

	<section class="prose mt-20 md:mt-28" aria-labelledby="start">
		<h2 id="start">Get Davandi</h2>
		<div class="max-w-184 text-ink-2">
			<p>
				You need a Mac with an up-to-date <a href="https://rustup.rs">Rust</a>, <a href="https://nodejs.org">Node</a> 22, 24 or 26, and Apple’s
				command line tools. The <a href={link(PRIVACY.path)}>privacy policy</a> says what Davandi keeps and sends.
			</p>
		</div>
		<pre><code>git clone https://github.com/ashishkaloge/davandi.git davandi-source
cd davandi-source
npm ci
npm run release
./target/release/davandi</code></pre>
		<div class="max-w-184 text-ink-2">
			<p>
				It opens in your browser at <code>localhost:4747</code>, on your own computer. From there, connect an agent and your first account. Bluesky is the quickest one to start
				with. <a href={link(SCHEDULE.path)}>How to connect Bluesky, Threads and LinkedIn</a>, or <a href="{REPO}#start">the full guide on GitHub</a>.
			</p>
		</div>
	</section>

	<div class="prose mt-20 max-w-184 md:mt-28"><Questions questions={QUESTIONS} /></div>

	<section class="mt-20 max-w-184 md:mt-28" aria-labelledby="name">
		<h2 id="name" class="text-head font-semibold">The name</h2>
		<p class="mt-3 text-ink-2">
			A davandi (<span lang="mr">दवंडी</span>) is the public announcement once made by beating a drum through the village. The icon is that drum: small, brass and narrow at the waist,
			played with one thin stick.
		</p>
	</section>
</div>
