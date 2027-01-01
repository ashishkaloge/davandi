import type { Post, Version } from './api.ts';

/** `2026-12-27` on the reader's own clock */
export const dayKey = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;

/** Whole weeks from Monday that cover the month. */
export function weeksOf(year: number, month: number): Date[][] {
	const first = new Date(year, month, 1);
	const start = 1 - ((first.getDay() + 6) % 7);
	const days = new Date(year, month + 1, 0).getDate();
	const weeks: Date[][] = [];
	for (let d = start; d <= days; d += 7) weeks.push(Array.from({ length: 7 }, (_, i) => new Date(year, month, d + i)));
	return weeks;
}

export interface Entry {
	post: Post;
	version: Version;
	at: string;
}
/** Everything with a time, by day. A post that is out stands at the time it went. */
export function byDay(list: Post[]): Map<string, Entry[]> {
	const days = new Map<string, Entry[]>();
	const all = list.flatMap((post) => post.versions.map((version) => ({ post, version, at: version.sent_at ?? version.due_at }))).filter((e): e is Entry => !!e.at);
	for (const e of all.sort((a, b) => Date.parse(a.at) - Date.parse(b.at))) {
		const key = dayKey(new Date(e.at));
		days.set(key, [...(days.get(key) ?? []), e]);
	}
	return days;
}

/** Keep local dates intact across daylight saving changes and month boundaries. */
export function weekOf(date: Date): Date[] {
	const monday = date.getDate() - (date.getDay() + 6) % 7;
	return Array.from({ length: 7 }, (_, i) => new Date(date.getFullYear(), date.getMonth(), monday + i));
}

/** Date and time inputs use local wall time. Avoid silently rolling a missing hour forward. */
export const wallTime = (date: Date) => dayKey(date) + 'T' + String(date.getHours()).padStart(2, '0') + ':' + String(date.getMinutes()).padStart(2, '0');

export function proposedTime(value: string): string | null {
	const date = new Date(value);
	return Number.isFinite(date.getTime()) && wallTime(date) === value ? date.toISOString() : null;
}

export const movable = (version: Version) =>
	!version.sent_at && !!version.due_at && (version.status === 'waiting' || version.status === 'scheduled');
