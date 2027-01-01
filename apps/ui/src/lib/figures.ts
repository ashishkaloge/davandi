import type { TotalTile, TrafficTile, YouTube } from './api';
import type { Figure } from './Figures.svelte';
import { count, num, plural, span, watched, weekNote } from './format';

function trafficNotes(t: TrafficTile): string[] {
	const before = t.previous_7_days;
	const notes = [t.last_7_days.count === null ? '' : weekNote(t.last_7_days)];
	if (before.count !== null) {
		const partly = before.days_recorded < 7 ? ` in ${before.days_recorded} days` : '';
		notes.push(`${num(before.count)} the week before${partly}`);
	}
	if (t.today_so_far) notes.push(`${num(t.today_so_far)} more today`);
	return notes.filter(Boolean);
}
const totalNotes = (t: TotalTile) => [t.new_last_7_days ? `${num(t.new_last_7_days)} new this week` : 'None new this week'];

export const githubFigures = (o: { views: TrafficTile; clones: TrafficTile; stars: TotalTile; forks: TotalTile }): Figure[] => [
	{ label: 'Views this week', value: count(o.views.last_7_days.count), notes: trafficNotes(o.views) },
	{ label: 'Clones this week', value: count(o.clones.last_7_days.count), notes: trafficNotes(o.clones) },
	{ label: 'Stars', value: num(o.stars.total), notes: totalNotes(o.stars) },
	{ label: 'Forks', value: num(o.forks.total), notes: totalNotes(o.forks) }
];

/** Numbers side by side, with no difference or total worked out: YouTube's rules bar those. */
export function youtubeFigures(y: YouTube): Figure[] {
	const now = y.last_7_days;
	const before = y.previous_7_days;
	const subscribers = y.channel?.subscribers ?? null;
	return [
		{
			label: 'Views',
			value: count(now?.views ?? null),
			notes: now ? [span(now.from, now.to), ...(before ? [`${num(before.views)} the 7 days before`] : [])] : []
		},
		{ label: 'Watch time', value: now ? watched(now.minutes_watched) : 'No data', notes: before ? [`${watched(before.minutes_watched)} before`] : [] },
		{
			label: 'Subscribers',
			value: subscribers === null ? 'Hidden' : num(subscribers),
			notes: now ? [`${num(now.subscribers_gained)} joined, ${num(now.subscribers_lost)} left`] : []
		},
		{ label: 'Likes', value: count(now?.likes ?? null), notes: now ? [plural(now.comments, 'comment'), plural(now.shares, 'share')] : [] }
	];
}
