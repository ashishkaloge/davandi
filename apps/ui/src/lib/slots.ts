import type { Post, PostingTime } from './api.ts';
import { posts } from './posts.svelte.ts';

export const weekdays = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

/** A suggestion only. The queue rechecks the account, time and limits on approval. */
export function nextSlot(account: string, after: number, list: Post[], times: PostingTime[] = posts.rules?.posting_times?.[account] ?? []): number | null {
	if (!times.length || !Number.isFinite(after)) return null;
	const busy = new Set<number>();
	for (const post of list) {
		for (const v of post.versions) {
			if (v.account === account && v.due_at && ['waiting', 'scheduled', 'sending'].includes(v.status)) {
				busy.add(Math.floor(Date.parse(v.due_at) / 60000));
			}
		}
	}
	const start = new Date(after);
	let next = Infinity;
	for (const { day, at } of times) {
		const offset = (day + 8 - start.getDay()) % 7;
		const [hour, minute] = at.split(':').map(Number);
		if (hour === undefined || minute === undefined) continue;
		// One week per occupied occurrence, plus the current week and a DST gap.
		for (let week = 0; week <= busy.size + 2; week++) {
			const when: Date = new Date(start.getFullYear(), start.getMonth(), start.getDate() + offset + week * 7, hour, minute);
			if (when.getTime() >= next) break;
			if (when.getTime() <= after || when.getHours() !== hour || when.getMinutes() !== minute) continue;
			if (busy.has(Math.floor(when.getTime() / 60000))) continue;
			next = when.getTime();
			break;
		}
	}
	return Number.isFinite(next) ? next : null;
}
