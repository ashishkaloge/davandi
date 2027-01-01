<script lang="ts">
	import { link, REPO } from '#lib/address.ts';
	import Article from '#lib/parts/Article.svelte';
	import Table from '#lib/parts/Table.svelte';
	import { CHECKED } from '#lib/rivals.ts';
	import type { Question } from '#lib/schema.ts';
	import { MCP, TRAFFIC } from '#lib/site.ts';
	import script from './keep-traffic.sh?raw';
	import workflow from './keep-traffic.yml?raw';

	const WAYS = {
		caption: 'Three free ways to keep GitHub traffic',
		first: 'What',
		columns: ['Script', 'GitHub Action', 'Davandi'],
		rows: [
			{ name: 'Runs on', cells: ['Any computer with GitHub’s gh', 'GitHub’s servers', 'Your Mac or Linux computer'] },
			{ name: 'You have to', cells: ['Run it at least once in two weeks', 'Renew its token when that ends', 'Have it open once in two weeks'] },
			{ name: 'Repos', cells: ['One each time', 'The ones you set up', 'All that you own and choose'] },
			{ name: 'Result', cells: ['A CSV file', 'A CSV file in a repo', 'A dashboard, with the data in one file'] }
		]
	};
	const QUESTIONS: Question[] = [
		{
			q: 'Can I get GitHub traffic from before the last 14 days?',
			a: 'Only if something saved it in time. GitHub offers no way to see older days, so no tool can bring them back. Start saving today, and your history begins 14 days ago.'
		},
		{
			q: 'Can I add up the unique visitors of each day?',
			a: 'No. A person who comes on three days counts once on each of them, so the sum is too high. Views and clones can be added up. Unique visitors can’t.'
		},
		{
			q: 'Who can see the traffic of a repo?',
			a: 'Only people who can push to it. On GitHub’s Free plan only public repos have these numbers, but the numbers themselves aren’t public, so think twice before you save them in a public repo.'
		}
	];
</script>

<Article page={TRAFFIC} questions={QUESTIONS}>
	{#snippet lead()}
		<p>
			GitHub shows the views and clones of a repo for the last 14 days only, and no setting changes that. To keep them longer, save them somewhere else at
			least once every 14 days. A small script, a scheduled GitHub Action and Davandi, a free dashboard for your Mac, can each do it.
		</p>
	{/snippet}

	<h2 id="ways">Three free ways to keep GitHub traffic</h2>
	<Table {...WAYS} />

	<h2 id="script">1. A small script</h2>
	<p>
		This one needs <a href="https://cli.github.com">GitHub’s command line tool</a>, signed in to an account that can push to the repo. Save it as
		<code>keep-traffic.sh</code>:
	</p>
	<pre><code>{script.trim()}</code></pre>
	<p>Then run it once a week, always in the same folder:</p>
	<pre><code>sh keep-traffic.sh OWNER/REPO</code></pre>
	<p>
		It writes one line for each day, with the date, views or clones, the count and the unique count. When a day comes again, its newest line replaces the old
		one, because the count of a day grows until that day is over. Days that GitHub no longer shows stay in your file.
	</p>

	<h2 id="action">2. A scheduled GitHub Action</h2>
	<p>
		An Action runs the same script on GitHub’s servers, so your computer can be off. Its built-in token can’t read traffic, so it needs
		<a href="https://docs.github.com/en/actions/tutorials/authenticate-with-github_token">a token of your own</a>.
	</p>
	<ol>
		<li>Make a private repo for the numbers, and put <code>keep-traffic.sh</code> in it.</li>
		<li>
			<a href="https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens">Create a fine-grained token</a> for
			the repo you want to watch, with <strong>Administration</strong> set to <strong>Read-only</strong>. Note the day it ends, because the saving stops then.
		</li>
		<li>In the private repo, add it under <strong>Settings → Secrets and variables → Actions</strong> with the name <code>TRAFFIC_TOKEN</code>.</li>
		<li>
			Save this there as <code>.github/workflows/traffic.yml</code>, with the repo you want to watch in place of <code>OWNER/REPO</code>:
		</li>
	</ol>
	<pre><code>{workflow.trim()}</code></pre>
	<p>
		Then open <strong>Actions → Keep traffic</strong> and press <strong>Run workflow</strong> once, to see that the file appears. Keep this repo private. In a public
		one everyone can read your numbers, and GitHub
		<a href="https://docs.github.com/en/actions/how-tos/manage-workflow-runs/disable-and-enable-workflows">switches a schedule off</a> after 60 days without activity.
	</p>

	<h2 id="davandi">3. Davandi</h2>
	<p>
		<a href={link('/')}>Davandi</a> is a free, open source social media scheduler that I make, and this is its other half. While it runs, it reads the numbers of
		every repo you own and choose once an hour and keeps them in one file on your computer. One run in 14 days is enough to miss nothing.
	</p>
	<ul>
		<li>Views, clones, visitor sources, stars, forks, commits, issues and releases, for all your repos on one page.</li>
		<li>Your YouTube channel and your posts beside them, if you connect those.</li>
		<li><a href={link(MCP.path)}>Claude, Codex and other agents</a> can read the same numbers, so you can ask “how did my repos do this week?”.</li>
	</ul>
	<p>
		It needs a key that can only read, and it <a href="{link('/')}#start">has to be built once</a>, because there’s no ready download yet. It covers repos that you
		own yourself, and not those of an organisation. <a href="{REPO}#the-key">Which permissions the key needs</a>
	</p>

	<h2 id="careful">What to watch for</h2>
	<ul>
		<li><strong>Today isn’t finished.</strong> GitHub counts in days of UTC, so the number of the current day still grows.</li>
		<li>
			<strong>Unique visitors can’t be added up.</strong> In
			<a href="https://docs.github.com/en/rest/metrics/traffic">GitHub’s own example</a> the days add up to 4,630, but the whole period had 3,782.
		</li>
		<li>
			<strong>A gap isn’t a zero.</strong> In September 2026
			<a href="https://github.com/orgs/community/discussions/208852">GitHub’s counter stood still</a> for many repos. So read all 14 days each time, as the script
			does, and it picks up what GitHub fills in later.
		</li>
		<li>
			<strong>Visitor sources and popular pages have no dates.</strong> GitHub gives only the top 10 of the last 14 days, so the script leaves them out.
		</li>
		<li>
			<strong>Stars don’t need saving.</strong> GitHub’s API
			<a href="https://docs.github.com/en/rest/activity/starring">gives their daily count</a> back to the week a public repo was made, without stars that were taken
			back.
		</li>
	</ul>

	<h2 id="tools">Other tools that keep GitHub traffic</h2>
	<p>Their code is open too. This is what their own pages say, read on {CHECKED}. I haven’t tried them.</p>
	<ul>
		<li><a href="https://github.com/jgehrcke/github-repo-stats">github-repo-stats</a> is a GitHub Action that saves the numbers every day and makes a report.</li>
		<li><a href="https://github.com/taylorwilsdon/git-clone-stats">git-clone-stats</a> is a command line tool that keeps them in one file on your computer.</li>
		<li><a href="https://github.com/hrodrig/gghstats">gghstats</a> is one program with a dashboard and CSV export.</li>
		<li><a href="https://github.com/JeanExtreme002/GitMetrics">GitMetrics</a> is a dashboard on your own computer that starts with <code>npx</code>.</li>
		<li><a href="https://github.com/vladkens/ghstats">ghstats</a> is a dashboard for a server of your own, with Docker.</li>
		<li><a href="https://github.com/repohistory/repohistory">repohistory</a> is a hosted service, free for one repo.</li>
	</ul>
</Article>
