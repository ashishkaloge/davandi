import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { page } from './test-page.svelte.ts';
import { dayKey, movable, proposedTime, wallTime, weekOf } from './lib/calendar.ts';
import { posts } from './lib/posts.svelte.ts';
import type { Post, Version } from './lib/api.ts';
import Schedule from './routes/schedule/+page.svelte';

vi.mock('$app/state', () => import('./test-page.svelte.ts'));

const key = 'one+two&three';
const due = new Date(2040, 0, 6, 17, 15);
const later = new Date(2040, 0, 9, 17, 15);
const version: Version = {
	id: 27, platform: 'x', format: 'post', account: key, title: '', text: 'First line\nFull post', comments: ['Follow-up'],
	repo: '', tag: '', media: null, status: 'waiting', due_at: due.toISOString(), approved: false,
	approved_in: null, approved_at: null, approved_words: null, problem: null, url: null, sent_at: null, file: null
};
const post: Post = { id: 7, author: null, created_at: '', updated_at: '', revision: 3, versions: [version] };
const account = { key, name: 'First account', ends_at: null, renew_idle: true, problem: null };
const button = (name: string) => [...document.querySelectorAll('button')].find((b) => (b.ariaLabel || b.textContent?.trim()) === name)!;
function click(node: HTMLElement) {
	node.click();
	flushSync();
}
const reschedule = () => document.querySelector<HTMLButtonElement>('button[aria-label^="Reschedule"]')!;
let component: ReturnType<typeof mount> | undefined;
const writes: [string, unknown][] = [];
let conflict = false;
let polls = 0;

beforeEach(() => {
	HTMLDialogElement.prototype.showModal ??= function () { this.open = true; };
	page.url = new URL('http://localhost/schedule?month=2040-01&account=' + encodeURIComponent(key));
	writes.length = 0;
	conflict = false;
	polls = 0;
	posts.list = [];
	posts.rules = null;
	posts.error = '';
	vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
		if (url === '/api/posting') return Response.json({
			formats: [{ platform: 'x', platform_name: 'X', name: 'Post', format: 'post' }],
			publishers: ['x'], accounts: {}, connected: ['x'], destinations: { x: [account, { ...account, name: 'Other account', key: 'other' }] }
		});
		if (url === '/api/posts') return Response.json([post, { ...post, id: 8, versions: [{ ...version, id: 28, account: 'other' }] }]);
		if (url === '/api/status') throw new Error(`Look ${++polls}`);
		const body = JSON.parse(String(init?.body));
		writes.push([url, body]);
		if (conflict) return Response.json({ error: 'Changed' }, { status: 409 });
		return Response.json({ ...post, revision: 4, versions: [{ ...version, due_at: body.at, status: 'scheduled' }] });
	});
});

async function show() {
	component = mount(Schedule, { target: document.body });
	await vi.waitFor(() => { flushSync(); expect(posts.rules).toBeTruthy(); });
}

afterEach(async () => {
	if (component) await unmount(component);
	component = undefined;
	vi.unstubAllGlobals();
});

test('week stays local across years and only unsent, timed requests and plans are movable', () => {
	expect(weekOf(new Date(2027, 0, 3)).map(dayKey)).toEqual(['2026-12-28', '2026-12-29', '2026-12-30', '2026-12-31', '2027-01-01', '2027-01-02', '2027-01-03']);
	expect(proposedTime('2040-02-30T12:00')).toBeNull();
	expect(proposedTime(wallTime(later))).toBe(later.toISOString());
	expect(movable({ ...version, status: 'scheduled' })).toBe(true);
	expect(movable({ ...version, sent_at: due.toISOString() })).toBe(false);
	expect(movable({ ...version, due_at: null })).toBe(false);
	for (const status of ['draft', 'missed', 'failed', 'sending', 'sent', 'partly'] as const) expect(movable({ ...version, status })).toBe(false);
});

test('review count and links stay scoped across views and when the account disappears', async () => {
	await show();
	const check = () => {
		const links = [...document.querySelectorAll('a[href^="/approve"]')];
		expect(links[0]!.textContent?.trim()).toBe('Review 1 post');
		expect(links.length).toBeGreaterThan(1);
		for (const link of links) expect(link.getAttribute('href')).toBe('/approve?account=' + encodeURIComponent(key));
	};
	check();
	click(button('Week'));
	expect(document.querySelectorAll('ol li')).toHaveLength(7);
	click(button('The week after'));
	check();
	click(button('The week after'));
	expect(document.querySelector<HTMLTimeElement>('ol time')?.dateTime).toBe('2040-01-09');
	click(button('List'));
	check();
	posts.rules = { ...posts.rules!, destinations: { x: [] } };
	flushSync();
	check();
	expect(reschedule()).toBeNull();
});

test('dragging proposes a local date and only explicit approval saves the reviewed version', async () => {
	await show();
	const link = document.querySelector('ol a[draggable="true"]')!;
	const cell = document.querySelector('time[datetime="2040-01-09"]')!.parentElement!;
	const dataTransfer = { setData: vi.fn(), clearData: vi.fn() };
	const drag = (target: Element, type: string) => {
		target.dispatchEvent(Object.assign(new Event(type, { bubbles: true, cancelable: true }), { dataTransfer }));
		flushSync();
	};
	drag(link, 'dragstart');
	drag(cell, 'dragover');
	drag(cell, 'drop');
	const dialog = document.querySelector('dialog[open]')!;
	for (const text of ['Full post', 'Follow-up', 'First account']) expect(dialog.textContent).toContain(text);
	expect(dialog.querySelector('input')?.value).toBe(wallTime(later));
	expect(writes).toEqual([]);
	click(button('Approve new time'));
	await vi.waitFor(() => expect(document.querySelector('dialog')).toBeNull());
	expect(writes).toEqual([['/api/versions/27/schedule', { at: later.toISOString(), revision: 3, account: key }]]);
	expect(polls, 'the menu counts what waits').toBe(1);
	expect(document.querySelector('time[datetime="2040-01-09"]')!.parentElement!.textContent).toContain('First line');
});

test('the clock supports cancellation and blocks a stale review after a queue refresh', async () => {
	await show();
	click(reschedule());
	expect(button('Approve new time').disabled).toBe(true);
	click(button('Cancel'));
	expect(document.querySelector('dialog')).toBeNull();
	click(reschedule());
	const input = document.querySelector('dialog input') as HTMLInputElement;
	input.value = wallTime(later);
	input.dispatchEvent(new Event('input', { bubbles: true }));
	flushSync();
	expect(button('Approve new time').disabled).toBe(false);
	posts.list = [{ ...post, revision: 5 }];
	flushSync();
	expect(button('Approve new time').disabled).toBe(true);
	expect(document.querySelector('dialog')!.textContent).toContain('post or account changed');
	expect(writes).toEqual([]);
});

test('a rejected revision keeps the review error visible and never retries automatically', async () => {
	await show();
	conflict = true;
	click(reschedule());
	const input = document.querySelector('dialog input') as HTMLInputElement;
	input.value = wallTime(later);
	input.dispatchEvent(new Event('input', { bubbles: true }));
	flushSync();
	click(button('Approve new time'));
	await vi.waitFor(() => expect(document.querySelector('dialog [role="alert"]')?.textContent).toContain('post or account changed'));
	expect(writes).toHaveLength(1);
});
