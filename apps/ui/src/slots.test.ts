import { expect, test, vi } from 'vitest';
import type { Post } from './lib/api.ts';
vi.mock('$app/state', () => import('./test-page.svelte.ts'));
import { nextSlot } from './lib/slots.ts';

test('the next free minute respects local weekdays, other accounts, waiting posts and week rollover', () => {
	const start = new Date(2030, 0, 7, 8); // Monday
	const monday = (week: number) => new Date(2030, 0, 7 + week * 7, 9).getTime();
	const times = [{ day: 0, at: '09:00' }];
	const list = [{ versions: [
		{ account: 'one', status: 'waiting', due_at: new Date(monday(0) + 12000).toISOString() },
		{ account: 'one', status: 'scheduled', due_at: new Date(monday(1)).toISOString() }
	] }] as Post[];
	expect(nextSlot('one', +start, list, times)).toBe(monday(2));
	expect(nextSlot('two', +start, list, times)).toBe(monday(0));
	expect(nextSlot('two', monday(0), list, times)).toBe(monday(1));
	expect(nextSlot('two', +start, list, [])).toBeNull();
});
