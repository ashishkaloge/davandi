import type { CountPoint, DayPoint, WeekPoint, YouTube } from './api';
import type { Bar } from './Beats.svelte';
import { month, weekNote } from './format';
import { DAILY_UP_TO } from './state.svelte';

/** Day by day for a short range, and week by week for a long one. */
export function trafficBars(r: { weeks: WeekPoint[]; days: DayPoint[] }, what: 'views' | 'clones'): Bar[] {
	if (r.weeks.length <= DAILY_UP_TO) {
		return r.days.slice(-7 * r.weeks.length).map((d, i, all) => ({
			from: d.day,
			to: d.day,
			value: d[what],
			note: i === all.length - 1 ? 'Today so far' : '',
			unfinished: i === all.length - 1,
			fresh: d.still_on_github
		}));
	}
	return r.weeks.map((w) => ({
		from: w.from,
		to: w.to,
		value: w[what].count,
		note: weekNote(w[what]),
		partial: w[what].count !== null && w[what].days_recorded < 7,
		fresh: w.still_on_github
	}));
}

export const step = (weeks: unknown[]) => (weeks.length <= DAILY_UP_TO ? 'day' : 'week');

export const countBars = (points: CountPoint[]): Bar[] =>
	points.map((p) => ({ from: p.from, to: p.to, value: p.count, fresh: true }));

/** Day by day up to 13 weeks, and month by month beyond, just as YouTube reports them. */
export function youtubeBars(y: YouTube, weeks: number): Bar[] {
	const last = y.last_7_days?.to;
	if (!last) return [];
	if (y.months.length) {
		return y.months.map((m, i) => ({
			from: `${m.period}-01`,
			to: `${m.period}-01`,
			name: month(m.period, true),
			short: month(m.period),
			value: m.views,
			note: i === y.months.length - 1 ? 'So far' : '',
			unfinished: i === y.months.length - 1,
			fresh: true
		}));
	}
	const views = new Map(y.days.map((d) => [d.period, d.views]));
	return Array.from({ length: weeks * 7 }, (_, i) => {
		const d = new Date(Date.parse(last) - (weeks * 7 - 1 - i) * 86_400_000).toISOString().slice(0, 10);
		return { from: d, to: d, value: views.get(d) ?? null, fresh: true };
	});
}
