import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, test, vi } from 'vitest';
import { performanceCsv } from './export.ts';
import Analytics from './+page.svelte';
import Performance from './Performance.svelte';
import type { PerformanceReport, Published } from '#lib/social.ts';

vi.mock('$app/state', () => import('../../test-page.svelte.ts'));

const at = '2026-11-05T00:00:00Z';
const report: PerformanceReport = {
	from: null, to: null, metric: 'likes', reading: 'latest',
	accounts: [{
		platform: 'x', account: 'demo', published: 2, recommendation: 'Compare again.',
		coverage: { latest: 1, day: 1, week: 1, paired: 1 },
		top_posts: [{
			version_id: 4, sent_at: at, latest: { at, value: 0 }, day: { at, value: 3 },
			week: { at, value: 0 }, change_day_to_week: -3
		}],
		other_posts: [{ version_id: 3, sent_at: at, latest: { at, value: null }, day: null, week: null, change_day_to_week: null }]
	}]
};
let component: object | undefined;
afterEach(() => {
	if (component) void unmount(component);
	component = undefined;
	document.body.innerHTML = '';
	vi.unstubAllGlobals();
});

test('CSV distinguishes missing counts and zero, includes unranked rows and escapes formulas', () => {
	const records = performanceCsv(report).split('\r\n');
	expect(records).toHaveLength(4);
	expect(records[1]).toContain(`,"${at}",0,"${at}",3,"${at}",0,-3`);
	expect(records[2]).toContain(`,"${at}","","","","","",""`);
	for (const dangerous of ['=SUM(1,2)', ' \t+1', '\n-2', '@LOOKUP("x")', '\uFEFF＝1']) {
		const account = { ...report.accounts[0]!, account: dangerous };
		expect(performanceCsv({ ...report, accounts: [account] })).toContain(`"'${dangerous.replaceAll('"','""')}"`);
	}
});

test('the report requests only saved counts for the selected account and dates and clears stale exports', async () => {
	const paths: string[] = [];
	vi.stubGlobal('fetch', async (path: string, init?: RequestInit) => {
		expect(init?.method).toBeUndefined();
		paths.push(path);
		const params = new URL(path, 'http://localhost').searchParams;
		if (params.has('from')) return Response.json({ ...report, accounts: [] });
		if (params.get('metric') === 'shares') return Response.json({ error: 'Read failed' }, { status: 500 });
		return Response.json(report);
	});
	const entries = [{ id: 4, platform: 'x', account: 'demo', title: '', text: '<img src=x>' } as Published];
	component = mount(Performance, {
		target: document.body,
		props: { platform: 'x', account: 'demo', refresh: 0, entries, name: () => 'Studio' }
	});
	const wait = (text: string) => vi.waitFor(() => {
		flushSync();
		expect(document.body.textContent).toContain(text);
	});
	await wait('Download CSV');
	expect(paths).toEqual(['/api/performance?metric=likes&reading=latest&platform=x&account=demo']);
	expect(document.body.textContent).toContain('1 of 2 posts');
	expect(document.body.textContent).toContain('-3');
	expect(document.querySelector('img')).toBeNull();
	expect(document.querySelector('a')?.getAttribute('href')).toBe('/analytics?post=4');
	const metric = document.querySelector<HTMLSelectElement>('select[aria-label="Metric"]')!;
	metric.value = 'shares';
	metric.dispatchEvent(new Event('change', { bubbles: true }));
	await wait('Read failed');
	expect(document.body.textContent).not.toContain('Download CSV');
	const [from, to] = document.querySelectorAll<HTMLInputElement>('input[type="date"]');
	from!.value = '2026-12-01';
	from!.dispatchEvent(new Event('input', { bubbles: true }));
	await wait('No posts match');
	expect(paths.at(-1)).toContain('from=2026-12-01');
	const previous = paths.length;
	to!.value = '2026-11-30';
	to!.dispatchEvent(new Event('input', { bubbles: true }));
	await wait('Choose an end date');
	expect(paths.length).toBe(previous);
});

test('Analytics passes its account and platform filters into comparisons and removes exports while switching', async () => {
	const requests: string[] = [];
	const post = { title: '', platform: 'x', format: 'post', status: 'sent', sent_at: at, social_ready: true };
	const responses: Record<string, unknown> = {
		'/api/posts': [{ versions: [
			{ ...post, account: 'demo', id: 4, text: 'First example' },
			{ ...post, account: 'other', id: 8, text: 'Second example' }
		] }],
		'/api/posting': {
			accounts: {}, publishers: ['x'], connected: ['x'],
			destinations: { x: [{ key: 'demo', name: 'Studio' }, { key: 'other', name: 'Team' }] }
		},
		'/api/insights': {}, '/api/versions/4/insights': {}, '/api/versions/8/insights': {}
	};
	vi.stubGlobal('fetch', async (path: string, init?: RequestInit) => {
		expect(init?.method).toBeUndefined();
		if (!path.startsWith('/api/performance?')) return Response.json(responses[path]);
		requests.push(path);
		if (path.endsWith('account=other')) return Response.json({ ...report, accounts: [] });
		return Response.json(report);
	});
	component = mount(Analytics, { target: document.body });
	const wait = (text: string) => vi.waitFor(() => {
		flushSync();
		expect(document.body.textContent).toContain(text);
	});
	const select = (label: string, value: string) => {
		const el = document.querySelector<HTMLSelectElement>(`select[aria-label="${label}"]`)!;
		el.value = value;
		el.dispatchEvent(new Event('change', { bubbles: true }));
		flushSync();
	};
	await wait('Compare posts');
	select('Filter by platform', 'x');
	select('Filter published posts by account', 'demo');
	expect(requests).toHaveLength(0);
	[...document.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Compare posts')!.click();
	await wait('Download CSV');
	expect(requests[0]).toContain('platform=x&account=demo');
	select('Filter published posts by account', 'other');
	await wait('No posts match');
	expect(requests.at(-1)).toContain('platform=x&account=other');
	expect(document.body.textContent).not.toContain('Download CSV');
	expect(document.body.textContent).not.toContain('First example');
});
