<script lang="ts">
	import { page } from '$app/state';
	import { Button, Command, Notice, Panel, Row, Select, Switch } from '@davandi/ui/primitives';
	import PlainPage from '#lib/PlainPage.svelte';
	import AccountHealth from './AccountHealth.svelte';
	import Brands from './Brands.svelte';
	import PostingTimes from './PostingTimes.svelte';
	import OutsideCount from './OutsideCount.svelte';
	import { AGENTS, agentName } from '#lib/agents.ts';
	import { api, type AgentAccounts, type AgentPolicies } from '#lib/api.ts';
	import { connectAt, PLATFORMS, type PlatformId } from '#lib/places.ts';
	import { posts } from '#lib/posts.svelte.ts';
	import { app, message } from '#lib/state.svelte.ts';

	let error = $state('');
	const rules = $derived(posts.rules);
	$effect(() => {
		void app.keychainVersion;
		void posts.read();
	});

	const requested = $derived(page.url.searchParams.get('agent') ?? '');
	let agent = $derived(/^[a-z](?:[a-z0-9_-]{0,30}[a-z0-9])?$/.test(requested) && requested !== 'davandi' ? requested : 'claude');
	let changes = $state.raw<AgentAccounts | null | undefined>();
	const assigned = $derived(changes === undefined ? rules?.agent_accounts : changes);
	const profiles = $derived([...new Set([...AGENTS.map((a) => a.id), ...Object.keys(assigned ?? {}), agent])].map((id) =>
		({ value: id, label: agentName(id) })));
	let policies = $state.raw<AgentPolicies>();
	const policy = $derived((policies ?? rules?.agent_policies)?.[agent] ?? { weekly: null, engagement: false });
	const caps = [1, 2, 3, 4, 5, 7, 10, 14, 21, 28, 35].map((value) => ({ value, label: `${value} a week` }));
	function configure(next: Partial<AgentPolicies[string]>) {
		changes = { ...assigned, [agent]: assigned?.[agent] ?? {} };
		policies = { ...(policies ?? rules?.agent_policies), [agent]: { ...policy, ...next } };
	}

	function reset() {
		policies = undefined;
		changes = undefined;
	}
	let busy = $state(false);
	async function saveAssignments(next: AgentAccounts | null) {
		if (busy) return;
		busy = true;
		try {
			posts.rules = await api.setAgents(next, policies);
			reset();
			error = '';
		} catch (e) {
			error = message(e);
		} finally {
			busy = false;
		}
	}
	function keys(platform: PlatformId) {
		const grant = assigned?.[agent]?.[platform];
		return Array.isArray(grant) ? grant : grant ? [grant] : [];
	}
	function choose(platform: PlatformId, key: string, allow: boolean) {
		if (busy) return;
		const choices = { ...assigned?.[agent] };
		const selected = keys(platform);
		const next = allow ? [...selected, key] : selected.filter((k) => k !== key);
		if (next.length) choices[platform] = next.length === 1 ? next[0]! : next;
		else delete choices[platform];
		if (allow && policy.engagement) configure({ engagement: false });
		changes = { ...assigned, [agent]: choices };
	}

	/** 0 stands for no limit, because a list needs a value for each choice. */
	const limits = $derived(
		[...new Set([1, 3, 5, 10, 25, rules?.daily_limit ?? 5])].sort((a, b) => a - b).map((n) => ({ value: n, label: `${n} a day` })).concat({ value: 0, label: 'No limit' })
	);
	async function set(only_here: boolean, daily: number | null) {
		const before = posts.rules;
		if (!before) return;
		// At once, so that a second change right after this one builds on it.
		posts.rules = { ...before, only_here, daily_limit: daily };
		try {
			await api.setPosting(only_here, daily);
			error = '';
		} catch (e) {
			posts.rules = before;
			error = message(e);
		}
	}
</script>

<PlainPage note="Choose where each agent can post and how you approve its work.">
	{#if error || posts.error}<Notice>{error || posts.error}</Notice>{/if}
	{#if rules}
		{#if rules.health}<AccountHealth health={rules.health} />{/if}
		{#if posts.brands.length || rules.publishers.flatMap((p) => posts.accounts(p)).length > 1}<Brands />{/if}
		<Panel>
			<Row title="Assign accounts by agent" note={assigned
				? 'Only listed accounts are available to each named MCP profile. Changing a selection pauses affected agent approvals.'
				: 'All agents share the connected accounts. Turn this on to select one or more accounts for each profile.'}>
				{#snippet control()}<Switch label="Assign accounts by agent" checked={!!assigned} onchange={(on) => { if (!busy) { reset(); changes = on ? rules.agent_accounts ?? {} : null; } }} />{/snippet}
			</Row>
			{#if assigned}
				<Row title="Agent" note="Choose a profile from your MCP setup. Unassigned platforms are unavailable.">
					{#snippet control()}<Select label="Agent profile" value={agent} options={profiles} onchange={(v) => (agent = v)} />{/snippet}
				</Row>
				<fieldset disabled={busy} class="min-w-0">
					{#each rules.publishers as platform (platform)}
						{const place = PLATFORMS[platform]}
						{const options = $derived(posts.accounts(platform).filter((a) => a.key && posts.destination(platform, null, a.key) === 'Ready'))}
						{const selected = $derived(keys(platform))}
						{const missing = $derived(selected.filter((key) => !options.some((a) => a.key === key)))}
						<div class="flex flex-wrap items-start justify-between gap-3 py-2">
							<span class="flex items-center gap-2 py-1"><place.Icon class="size-5 filled" aria-hidden="true" />{place.label}</span>
							{#if options.length || missing.length}
								<div class="min-w-0 space-y-1">
									{#each options as option (option.key)}
										<div class="flex items-center justify-between gap-3">
											<span class="wrap-anywhere">{option.name}</span>
											<Switch label={`Allow ${agent} on ${place.label} · ${option.name}`} checked={selected.includes(option.key)}
												onchange={(on) => choose(platform, option.key, on)} />
										</div>
									{/each}
									{#each missing as key (key)}
										<div class="flex flex-wrap items-center justify-between gap-2">
											<span class="text-sm text-bad">Needs reconnect · {posts.accounts(platform).find((a) => a.key === key)?.name ?? key.slice(0, 6)}</span>
											<Button variant="inline" onclick={() => choose(platform, key, false)}>Remove</Button>
										</div>
									{/each}
								</div>
							{:else}
								<Button variant="inline" href={connectAt(platform)}>Connect</Button>
							{/if}
						</div>
					{/each}
				</fieldset>
				{#if Object.keys(assigned[agent] ?? {}).length}
					<Row title="Weekly limit" note="Across these accounts, Monday to Sunday on this Mac. Includes scheduled posts, comments, attempts, replies and likes, plus any outside activity you enter.">
						{#snippet control()}
							<Select label="Weekly limit" options={[{ value: 0, label: 'No limit' }, ...caps]} value={policy.weekly ?? 0}
								onchange={(value) => { if (!busy) configure({ weekly: value || null }); }} />
						{/snippet}
					</Row>
					{#if policy.weekly && changes === undefined}
						{#key agent}<OutsideCount profile={agent} />{/key}
					{/if}
					<Row title="Allow replies and likes from {agentName(agent)}" note={rules.only_here
						? 'Your approval setting keeps replies and likes in Davandi.'
						: 'Off by default. If enabled, the agent must show you the exact action and report your approval. Davandi cannot verify the chat.'}>
						{#snippet control()}
							<Switch label="Allow replies and likes from this agent" checked={policy.engagement && !rules.only_here}
								onchange={(value) => { if (!busy && !rules.only_here) configure({ engagement: value }); }} />
						{/snippet}
					</Row>
				{/if}
			{/if}
			{#if changes !== undefined}
				<Row title={assigned ? 'Save assignments for all profiles?' : 'Share all accounts with every agent?'} note={!assigned
					? 'This clears individual assignments and limits. Posts approved in chat will wait for review.'
					: rules.agent_accounts
						? 'Posts approved in chat wait for review if the agent loses the account. Adding an account turns off replies and likes until you enable them again.'
						: 'Switching from shared accounts puts all scheduled posts approved in chat back in review. Only profiles with assignments can post.'}>
					{#snippet control()}
						<Button variant="ghost" disabled={busy} onclick={reset}>Cancel</Button>
						<Button variant="main" disabled={busy} onclick={() => saveAssignments(changes ?? null)}>Save assignments</Button>
					{/snippet}
				</Row>
			{/if}
		</Panel>
		<Panel>
			<Row
				title="Approve every post in Davandi"
				note={rules.only_here
					? "On. A yes in chat isn't enough. Each post waits for your approval here."
					: "Off. You can approve in chat. Davandi records the words your agent reports and cannot verify them."}
			>
				{#snippet control()}
					<Switch label="Approve every post in Davandi" checked={rules.only_here} onchange={(on) => set(on, rules.daily_limit)} />
				{/snippet}
			</Row>
			<Row title="Most posts for one day" note="Counts each destination on its scheduled day across all agents.">
				{#snippet control()}
					<div class="rounded-control bg-fill">
						<Select label="Most posts for one day" options={limits} value={rules.daily_limit ?? 0} onchange={(n) => set(rules.only_here, n || null)} />
					</div>
				{/snippet}
			</Row>
		</Panel>
		<PostingTimes />
		<Panel>
			<Row
				title="Connected for posting"
				note={rules.connected.length
					? new Intl.ListFormat('en').format(rules.connected.map((p) => PLATFORMS[p].label))
					: "None yet. Reading GitHub and YouTube is separate and can't post."}
			/>
			<Row title="When your Mac sleeps" note="Davandi sends from this Mac, so it has to be awake and running. A post more than 10 minutes late is marked as missed, and you decide what happens to it." />
		</Panel>
		<Panel>
			<Row title="Your posts as files" note="Every post is also a file in this folder, by platform and day, with where you approved it and its link. Your agents can write them there too. A post from a file always waits for your yes.">
				<Command label="the folder" text={rules.files.folder} />
				{#if rules.files.problems.length}
					<ul class="mt-4 space-y-1.5 text-sm text-bad">
						{#each rules.files.problems as p (p.file)}<li><span class="break-all">{p.file}</span> {p.problem}</li>{/each}
					</ul>
				{/if}
			</Row>
		</Panel>
	{/if}
</PlainPage>
