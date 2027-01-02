<script lang="ts">
	import { link, REPO } from '#lib/address.ts';
	import { TOOLS, TOOL_COUNT } from '#lib/facts.ts';
	import Article from '#lib/parts/Article.svelte';
	import type { Question } from '#lib/schema.ts';
	import { MCP, PRIVACY, SCHEDULE } from '#lib/site.ts';

	const QUESTIONS: Question[] = [
		{
			q: 'Can Claude post to LinkedIn by itself?',
			a: 'Not by itself. Through an MCP server such as Davandi, Claude Code can write a LinkedIn post, show it to you and schedule it after you say yes. Davandi then sends it through LinkedIn’s official API with your own developer app.'
		},
		{
			q: 'Does it work with Claude or ChatGPT on the web?',
			a: 'No. Davandi’s MCP server is a program on your Mac without an address on the internet, so only agents that run on the same Mac can start it, such as Claude Code and Codex.'
		},
		{
			q: 'Does the agent see my passwords or tokens?',
			a: 'No. The sign-ins stay in the macOS Keychain, and no tool returns one. An agent also can’t connect, change or remove an account.'
		},
		{
			q: 'How many posts can an agent make?',
			a: 'Five a day unless you change it, or say yes when your agent asks, and each platform counts as one. Your own posts don’t count. You can also set a weekly limit and choose which accounts each agent may use.'
		},
		{
			q: 'What happens if the same post might have gone out twice?',
			a: 'Davandi never repeats a request that may have published. If it can’t know the result, it marks the post as failed and asks you to look at the platform first. An agent can’t retry a failed post.'
		}
	];
</script>

<!-- A command may wrap between its words, but not inside one such as --start-on-use. -->
{#snippet command(line: string)}
	<pre><code>{#each line.split(' ') as word, i}{i ? ' ' : ''}<span class="whitespace-nowrap">{word}</span>{/each}</code></pre>
{/snippet}

<Article page={MCP} questions={QUESTIONS}>
	{#snippet lead()}
		<p>
			Davandi is a free, open source Mac app with a local MCP server. It gives Claude Code, Codex and other AI agents {TOOL_COUNT} tools to write, plan and
			check posts for LinkedIn, Threads, Bluesky, X, Facebook Pages, Instagram and YouTube. A post waits until you say yes.
		</p>
	{/snippet}

	<h2 id="connect">Connect your agent</h2>
	<p>
		<a href="{link('/')}#start">Install Davandi</a> and start it once. Open another Terminal window and run the line for your agent.
	</p>
	<h3>Claude Code</h3>
	{@render command('claude mcp add --scope user davandi -- "$(which davandi)" mcp --agent claude --start-on-use 4747')}
	<h3>Codex</h3>
	{@render command('codex mcp add davandi -- "$(which davandi)" mcp --agent codex --start-on-use 4747')}
	<h3>Other agents</h3>
	<p>
		The <a href="{REPO}#connect-agents">guide on GitHub</a> has the lines for Gemini CLI, GitHub Copilot CLI, Grok, Antigravity and OpenCode, and a button for
		Cursor. They follow each maker’s own guide. I use Claude Code and Codex myself, and haven’t tried all the others.
	</p>
	<p>
		With <code>--start-on-use</code>, Davandi starts quietly the first time a tool needs it, so you don’t have to keep a window open. Then ask your agent for
		something, such as:
	</p>
	<ul>
		<li>“Write a LinkedIn and a Bluesky post about my latest release, and plan them for tomorrow at 9.”</li>
		<li>“What is scheduled this week, and is any account about to expire?”</li>
		<li>“How did my repos do this week?”</li>
	</ul>

	<h2 id="approval">How approval works</h2>
	<ol>
		<li>The agent saves its posts in Davandi, one version for each platform, each with its account and time. Nothing goes out.</li>
		<li>It shows you every post in full. You say yes in the chat, or press <strong>Approve</strong> in Davandi.</li>
		<li>Davandi keeps where, when and in which words you said yes, and sends the post at its time.</li>
		<li>If the text, the account, the platform or the time changes after that, the yes is gone and Davandi asks again.</li>
	</ol>
	<p>
		<strong>The honest limit:</strong> a yes in the chat is what the agent reports, and Davandi can’t check it. Switch on
		<strong>Approve every post in Davandi</strong> if you want only your own press there to count. That keeps an honest agent from posting too early. It
		isn’t a wall against a harmful program that runs as you.
	</p>

	<h2 id="tools">The {TOOL_COUNT} tools</h2>
	{#each TOOLS as group (group.what)}
		<h3>{group.what}</h3>
		<p>
			{#each group.tools as tool, i (tool)}{i ? ', ' : ''}<code>{tool}</code>{/each}
		</p>
	{/each}
	<p>
		To read comments and post numbers, an agent needs accounts that you have assigned to it. Replies and likes from agents are off until you switch them on. X
		is left out of those tools, because X charges for each look. <a href="{REPO}#connect-agents">What each tool returns</a>
	</p>

	<h2 id="cannot">What an agent can’t do</h2>
	<ul>
		<li>Connect, change or remove an account, or read a sign-in.</li>
		<li>Change or delete a post that you wrote.</li>
		<li>End a pause you set, or switch off approval in Davandi.</li>
		<li>Retry a failed post, or publish to GitHub.</li>
	</ul>
	<p>These rules are in the connection itself, so a skill, a file or a web page can’t switch them off.</p>

	<h2 id="local">Local or hosted MCP server</h2>
	<p>
		Buffer, Postiz and others offer hosted MCP servers. Those are quicker to start, work from any device and post while your computer is off, and the service
		keeps the access to your accounts. Davandi runs on your Mac, uses developer apps that belong to you, and keeps the sign-ins in your Keychain. Your Mac then
		has to be awake when a post is due.
	</p>
	<p>
		One thing is the same for both: what an agent reads goes to the company behind that agent. <a href={link(PRIVACY.path)}>What Davandi keeps and sends</a>
	</p>
	<p>Next: <a href={link(SCHEDULE.path)}>connect Bluesky, Threads and LinkedIn</a>, where posting costs nothing.</p>
</Article>
