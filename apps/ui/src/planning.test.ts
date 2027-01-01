import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { page } from './test-page.svelte.ts';
import { posts } from './lib/posts.svelte.ts';
import Schedule from './routes/schedule/+page.svelte';

vi.mock('$app/state', () => import('./test-page.svelte.ts'));

const account = { key: 'studio', name: 'Studio', ends_at: null, renew_idle: true, problem: null };
const version = {
	id: 2, platform: 'threads', format: 'post', account: 'studio', title: '', text: 'Full text', comments: ['Follow-up'],
	topic: 'Garden', image_url: 'https://example.org/image.jpg', repo: '', tag: '', media: null, status: 'draft',
	due_at: null, approved: false, sent_at: null
};
const draft = { id: 1, author: null, created_at: '', updated_at: '', revision: 4, versions: [version] };
const first = {
	post_id: draft.id, version_id: version.id, revision: draft.revision, platform: 'threads', account: 'studio',
	account_name: 'Studio', at: '2040-01-09T09:30:00+05:30', draft: version,
	matches: [{ post_id: 4, version_id: 5, status: 'draft', at: null, similarity: 'similar' }]
};
const proposal = { timezone: 'local', plans: [first, {
	...first, post_id: 4, version_id: 5, at: '2040-01-09T11:00:00+05:30', draft: { ...version, id: 5, text: 'Full text!' }, matches: []
}] };
const button = (name: string) => [...document.querySelectorAll('button')].find((b) => b.textContent?.trim() === name)!;
function press(name: string) {
	button(name).click();
	flushSync();
}
let component: ReturnType<typeof mount>;
let conflict = false;
const requests: [string, string, unknown][] = [];

beforeEach(async () => {
	HTMLDialogElement.prototype.showModal ??= function () { this.open = true; };
	HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new Event('close')); };
	page.url = new URL('http://localhost/schedule?account=studio');
	requests.length = 0;
	conflict = false;
	posts.error = '';
	vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
		if (url === '/api/posting') return Response.json({
			formats: [{ platform: 'threads', platform_name: 'Threads', name: 'Post', format: 'post' }],
			publishers: ['threads'], accounts: {}, connected: ['threads'], posting_times: { studio: [{ day: 0, at: '09:30' }] },
			destinations: { threads: [account, { ...account, key: 'other', name: 'Other' }] }
		});
		if (url === '/api/posts') return Response.json([
			draft, { ...draft, id: 4, versions: [proposal.plans[1]!.draft] },
			{ ...draft, id: 6, versions: [{ ...version, id: 7, account: 'other', text: 'Filtered out' }] }
		]);
		requests.push([url, init!.method!, JSON.parse(String(init?.body))]);
		if (url === '/api/suggest_schedule') return Response.json(proposal);
		return conflict ? Response.json({ error: 'Changed' }, { status: 409 }) : Response.json(null);
	});
	component = mount(Schedule, { target: document.body });
	await vi.waitFor(() => { flushSync(); expect(button('Plan drafts')).toBeTruthy(); });
	press('Plan drafts');
	expect(document.querySelector('dialog[open]')?.textContent).not.toContain('Filtered out');
	press('Select all 2');
	press('Suggest times');
	await vi.waitFor(() => { flushSync(); expect(button('Approve and schedule 2 posts')).toBeTruthy(); });
});

afterEach(async () => {
	await unmount(component);
	posts.rules = null;
	posts.list = [];
	vi.unstubAllGlobals();
});

test('the review shows the scoped drafts, their attachments, times and duplicate warning before one approval', async () => {
	expect(requests).toEqual([['/api/suggest_schedule', 'POST', { version_ids: [2,5] }]]);
	const review = document.querySelector('dialog[open]')!;
	for (const detail of ['Threads post', 'Studio', 'Full text!', 'Follow-up', 'Garden', 'https://example.org/image.jpg', 'Similar text']) {
		expect(review.textContent).toContain(detail);
	}
	expect([...review.querySelectorAll('time')].map((t) => t.dateTime)).toEqual(proposal.plans.map((p) => p.at));
	press('Approve and schedule 2 posts');
	await vi.waitFor(() => { flushSync(); expect(document.body.textContent).toContain('Scheduled 2 posts.'); });
	expect(requests[1]).toEqual(['/api/schedule_plan', 'PUT', proposal]);
});

test('edits during review prevent submission and going back never reserves a slot', () => {
	posts.list = posts.list.map((p) => ({ ...p, revision: p.revision + 1 }));
	flushSync();
	expect(button('Approve and schedule 2 posts').disabled).toBe(true);
	press('Choose drafts');
	press('Cancel');
	expect(requests).toHaveLength(1);
});

test('a revalidation conflict requires a new proposal', async () => {
	conflict = true;
	press('Approve and schedule 2 posts');
	await vi.waitFor(() => { flushSync(); expect(document.querySelector('dialog [role="alert"]')?.textContent).toContain('new review'); });
	expect(button('Approve and schedule 2 posts').disabled).toBe(true);
	expect(requests).toHaveLength(2);
});

test('a publishing pause invalidates the reviewed selection', () => {
	posts.rules = { ...posts.rules!, health: { paused: true, restricted: false, accounts: [] } };
	flushSync();
	expect(button('Approve and schedule 2 posts').disabled).toBe(true);
	press('Choose drafts');
	expect(document.querySelector('dialog[open]')?.textContent).toContain('Publishing paused');
	expect(button('Suggest times').disabled).toBe(true);
	expect(requests).toHaveLength(1);
});
