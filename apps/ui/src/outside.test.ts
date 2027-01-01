import { flushSync, mount, unmount } from 'svelte';
import { expect, test, vi } from 'vitest';
import OutsideCount from './routes/posting/OutsideCount.svelte';

test('a corrected outside count replaces the total for the selected profile and week', async () => {
	const path = '/api/posting/week/writer';
	const week = { monday: '2026-12-28', sunday: '2027-01-03', limit: 4, davandi: 2, outside: 1 };
	const next = { ...week, monday: '2027-01-04', sunday: '2027-01-10', outside: 0 };
	const writes: unknown[] = [];
	vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => {
		if (url === path && init?.method === 'PUT') {
			const body = JSON.parse(String(init.body));
			writes.push(body);
			return Response.json({ ...week, outside: body.total });
		}
		if (url === path) return Response.json(week);
		if (url === path + '?day=2027-01-06') return Response.json(next);
		throw Error('Unexpected request');
	});
	const shown = mount(OutsideCount, { target: document.body, props: { profile: 'writer' } });
	const wait = (text: string) => vi.waitFor(() => {
		flushSync();
		expect(document.body.textContent).toContain(text);
	});
	try {
		await wait('1 of 4 left');
		const count = document.querySelector<HTMLInputElement>('input[inputmode="numeric"]')!;
		const save = document.querySelector<HTMLButtonElement>('button')!;
		const edit = (value: string) => {
			count.value = value;
			count.dispatchEvent(new Event('input', { bubbles: true }));
			flushSync();
		};
		edit('-1');
		expect(save.disabled).toBe(true);
		edit('2');
		save.click();
		await wait('0 of 4 left');
		edit('0');
		save.click();
		await wait('2 of 4 left');
		expect(writes).toEqual([
			{ monday: week.monday, previous: 1, total: 2 },
			{ monday: week.monday, previous: 2, total: 0 }
		]);
		const date = document.querySelector<HTMLInputElement>('input[type="date"]')!;
		date.value = '2027-01-06';
		date.dispatchEvent(new Event('change', { bubbles: true }));
		await wait('4 January 2027 to 10 January 2027');
		expect(writes).toHaveLength(2);
	} finally {
		await unmount(shown);
		vi.unstubAllGlobals();
	}
});
