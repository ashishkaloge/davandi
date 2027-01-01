import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import Inbox from './routes/inbox/+page.svelte';
import Analytics from './routes/analytics/+page.svelte';
import { page } from './test-page.svelte.ts';
import { posts } from './lib/posts.svelte.ts';
import { app } from './lib/state.svelte.ts';
import type { RepoRow, Status } from './lib/api.ts';
import { figures } from './lib/social.ts';

vi.mock('$app/state', () => import('./test-page.svelte.ts'));

HTMLDialogElement.prototype.showModal ??= function () { this.open = true; };
HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new Event('close')); };

const at = '2026-12-25T08:20:00Z';
const account = (key: string) => ({ key, name: key.toUpperCase(), problem: null, ends_at: null });
const rules = {
	publishers: ['linkedin', 'threads', 'x'], connected: ['threads', 'linkedin'],
	formats: ['linkedin', 'threads'].map((platform) => ({ platform, format: 'post', comment: 50, count: 'units' })),
	accounts: {}, destinations: { linkedin: [account('a')], threads: [account('b')] }
};
const sent = { sent_at: at, title: '', format: 'post', platform: 'linkedin', status: 'sent', account: 'a', social_ready: true };
const versions = [
	{ ...sent, id: 1, text: 'Original' },
	{ ...sent, id: 2, text: 'Another post', platform: 'threads', account: 'b', status: 'partly' },
	{ ...sent, id: 3, text: 'No receipt', social_ready: false },
	{ ...sent, id: 4, text: 'Still a draft', status: 'draft' },
	{ ...sent, id: 5, text: 'Outside account', platform: 'x', social_ready: false }
];
const incoming = { id: 'target', author: 'Reader', text: '<img src=x>', at, own: false, reply_status: null, like_status: null };
const history = {
	latest: { at, views: null, impressions: 10, likes: 0, replies: null, shares: 1 },
	day: { at, views: null, impressions: 9, likes: 0, replies: 0, shares: 0 }, week: null
};

let shown: object | undefined;
let responses: Record<string, unknown>;
let actions: [string, unknown][];
const text = () => document.body.textContent ?? '';
const press = (label: string) => {
	const button = [...document.querySelectorAll('button')].find((b) => b.textContent?.trim() === label);
	expect(button, label).toBeTruthy();
	button!.click();
	flushSync();
};
const wait = (label: string) => vi.waitFor(() => {
	flushSync();
	expect(text()).toContain(label);
});

beforeEach(() => {
	page.url = new URL('http://localhost/inbox?post=1');
	app.status = null;
	app.repos = [];
	posts.list = [];
	posts.rules = null;
	posts.error = '';
	actions = [];
	responses = {
		'/api/insights': {}, '/api/posting': rules, '/api/posts': [{ versions }],
		'/api/versions/1/conversation': { checked_at: at, comments: [incoming] },
		'/api/versions/1/engage': { status: 'sent' },
		'/api/versions/1/insights': history
	};
	vi.stubGlobal('fetch', async (path: string, init: RequestInit = {}) => {
		if (init.method === 'POST') {
			expect(init.headers).toMatchObject({ 'x-davandi': '1' });
			actions.push([path, JSON.parse(String(init.body))]);
		}
		const body = responses[path];
		return new Response(JSON.stringify(body ?? { error: 'Check the platform.' }), { status: body ? 200 : 500 });
	});
});

afterEach(() => {
	if (shown) void unmount(shown);
	shown = undefined;
	document.body.innerHTML = '';
	vi.unstubAllGlobals();
});

test('inbox reads only on demand and sends the reviewed text to the selected comment once', async () => {
	shown = mount(Inbox, { target: document.body });
	await wait('Check replies');
	expect(text()).not.toMatch(/No receipt|Still a draft|Outside account/);
	expect(actions).toEqual([]);
	press('Check replies');
	await wait('Reader');
	expect(document.querySelector('img')).toBeNull();
	press('Reply');
	const input = document.querySelector('textarea')!;
	input.value = 'Local example';
	input.dispatchEvent(new Event('input', { bubbles: true }));
	flushSync();
	press('Review reply');
	expect(document.querySelector('dialog')?.textContent).toContain('Local example');
	press('Cancel');
	expect(actions).toHaveLength(1);
	press('Review reply');
	press('Send reply');
	await wait('Replied');
	expect(actions.at(-1)).toEqual(['/api/versions/1/engage', { target: 'target', action: 'reply', text: 'Local example' }]);
	expect(actions).toHaveLength(2);
});

test('likes require confirmation and account changes clear the conversation', async () => {
	shown = mount(Inbox, { target: document.body });
	await wait('Check replies');
	press('Check replies');
	await wait('Reader');
	press('Like');
	expect(actions).toHaveLength(1);
	press('Confirm like');
	await wait('Liked');
	expect(actions.at(-1)).toEqual(['/api/versions/1/engage', { target: 'target', action: 'like' }]);
	const select = document.querySelector<HTMLSelectElement>('[aria-label="Filter published posts by account"]')!;
	select.value = 'b';
	select.dispatchEvent(new Event('change', { bubbles: true }));
	flushSync();
	expect(text()).not.toContain('Reader');
	expect(text()).toContain('Check recent replies on Threads.');
	expect(document.querySelector('a[href="/analytics?post=2"]')).toBeTruthy();
	expect(actions).toHaveLength(2);
});

test('an uncertain reaction is held, without retries', async () => {
	delete responses['/api/versions/1/engage'];
	shown = mount(Inbox, { target: document.body });
	await wait('Check replies');
	press('Check replies');
	await wait('Reader');
	press('Like');
	press('Confirm like');
	await wait('Unconfirmed activity');
	expect(actions).toHaveLength(2);
	expect([...document.querySelectorAll('button')].some((b) => b.textContent?.trim() === 'Like')).toBe(false);
});

test('analytics keeps missing numbers distinct from zero and requests fresh numbers explicitly', async () => {
	shown = mount(Analytics, { target: document.body });
	await wait('Reactions');
	const values = () => [...document.querySelectorAll('dd')].map((e) => e.textContent);
	expect(values()).toEqual(['10', '0', '—', '1']);
	press('24 hours');
	expect(values()[0]).toBe('9');
	press('7 days');
	expect(text()).toContain('No reading saved');
	expect(actions).toHaveLength(0);
	press('Update numbers');
	await wait('Reactions');
	expect(actions).toEqual([['/api/versions/1/insights', {}]]);
});

test('an empty inbox offers connections before any platform request', async () => {
	responses['/api/posts'] = [];
	responses['/api/posting'] = { ...rules, connected: [], destinations: {} };
	shown = mount(Inbox, { target: document.body });
	await wait('Connect Threads');
	for (const platform of ['linkedin', 'threads', 'x', 'bluesky', 'youtube', 'github']) {
		expect(document.querySelector(`a[href="/${platform}"]`)).toBeTruthy();
	}
	expect(actions).toHaveLength(0);
});

function select(label: string, value: string) {
	const el = document.querySelector<HTMLSelectElement>(`[aria-label="${label}"]`)!;
	el.value = value;
	expect(el.value).toBe(value);
	el.dispatchEvent(new Event('change', { bubbles: true }));
	flushSync();
}

function moreAccounts() {
	responses['/api/posting'] = {
		...rules,
		publishers: [...rules.publishers, 'bluesky'],
		connected: [...rules.connected, 'x', 'bluesky'],
		destinations: { ...rules.destinations, x: [account('x1')], bluesky: [account('bs')], linkedin: [account('a'), account('other')] }
	};
	responses['/api/posts'] = [{ versions: [
		...versions,
		{ ...sent, id: 6, account: 'x1', platform: 'x', text: 'X example' },
		{ ...sent, id: 7, account: 'bs', platform: 'bluesky', text: 'Sky example' },
		{ ...sent, id: 8, account: 'other', text: 'Second company' }
	] }];
	responses['/api/insights'] = { 1: history.latest, 8: { ...history.latest, impressions: 555 } };
	for (const id of [6, 7, 8]) {
		responses[`/api/versions/${id}/insights`] = history;
		responses[`/api/versions/${id}/conversation`] = { checked_at: at, comments: [{ ...incoming, can_reply: false }] };
	}
}

test('filters the summary and details together across two accounts on one platform', async () => {
	moreAccounts();
	shown = mount(Analytics, { target: document.body });
	await wait('555');
	expect(text()).toContain('Sky example');
	select('Filter by platform', 'linkedin');
	expect(text()).not.toMatch(/Sky example|X example/);
	select('Filter published posts by account', 'a');
	expect(text()).not.toMatch(/555|Second company/);
	select('Filter published posts by account', 'other');
	expect(text()).toContain('Second company');
	expect(text()).not.toContain('Original');
	expect(actions).toEqual([]);
});

test('X uses only saved analytics until a single check is confirmed', async () => {
	moreAccounts();
	shown = mount(Analytics, { target: document.body });
	await wait('Original');
	select('Filter by platform', 'x');
	await wait('Update numbers');
	press('Update numbers');
	expect(text()).toContain('Use X API credits?');
	press('Cancel');
	expect(actions).toEqual([]);
	press('Update numbers');
	press('Check once');
	await wait('Update numbers');
	expect(actions).toEqual([['/api/versions/6/insights', { confirm_x_cost: true }]]);
});

test('X Inbox is read-only and a pending cost decision cannot follow an account switch', async () => {
	moreAccounts();
	shown = mount(Inbox, { target: document.body });
	await wait('Check replies');
	select('Filter by platform', 'x');
	press('Check replies');
	expect(document.querySelector('dialog[open]')).toBeTruthy();
	select('Filter by platform', 'bluesky');
	expect(document.querySelector('dialog[open]')).toBeNull();
	expect(actions).toEqual([]);
	press('Check replies');
	await wait('Reader');
	expect(actions).toEqual([['/api/versions/7/conversation', {}]]);
	expect([...document.querySelectorAll('button')].some((b) => b.textContent?.trim() === 'Reply')).toBe(false);
	select('Filter by platform', 'x');
	expect(text()).not.toContain('Reader');
	press('Check replies');
	press('Check once');
	await wait('Reader');
	expect(actions.at(-1)).toEqual(['/api/versions/6/conversation', { confirm_x_cost: true }]);
	expect(document.querySelector('textarea')).toBeNull();
	expect(text()).not.toContain('Unanswered');
});

test('source comments require an explicit check on the selected video or repository', async () => {
	app.status = { login: 'Studio', has_key: true, last_sync: at, youtube: { connected: true, last_sync: at, channel: { title: 'Films' } } } as Status;
	app.repos = [{ name: 'Studio/tools', visible: true }, { name: 'Studio/archive', visible: false }] as RepoRow[];
	responses['/api/youtube?weeks=2'] = { latest_videos: [{ id: 'first', title: 'Video one' }, { id: 'next', title: 'Video two' }] };
	responses['/api/youtube/comments'] = { comments: [{ ...incoming, url: 'https://www.youtube.com/watch?v=first' }] };
	responses['/api/github/comments'] = { comments: [{ ...incoming, context: 'PR #5', url: 'https://github.com/Studio/tools/pull/5#issuecomment-1' }] };
	shown = mount(Inbox, { target: document.body });
	await wait('YouTube comments');
	press('YouTube comments');
	await wait('Video one');
	expect(actions).toEqual([]);
	press('Check comments');
	await wait('Reader');
	expect(document.querySelector('img')).toBeNull();
	select('Video', 'next');
	expect(text()).not.toContain('Reader');
	select('Filter by platform', 'github');
	await wait('Studio/tools');
	expect(text()).not.toContain('Studio/archive');
	press('Check comments');
	await wait('PR #5');
	expect(actions).toEqual([['/api/youtube/comments', { target: 'first' }], ['/api/github/comments', { target: 'Studio/tools' }]]);
});

test('account summaries preserve unknown metrics and distinguish reposts from impressions', () => {
	const totals = figures('x', [history.latest, { ...history.day, likes: 4, replies: null }]);
	expect(totals.map((s) => s.value)).toEqual([19, 4, null, 1]);
	expect(totals.map((s) => s.label)).toEqual(['Impressions', 'Likes', 'Replies', 'Reposts']);
});
