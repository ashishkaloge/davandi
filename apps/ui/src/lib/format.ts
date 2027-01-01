import type { Activity, Week } from './api';

const number = new Intl.NumberFormat('en');
const dayMonth = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', timeZone: 'UTC' });
const dayWithName = new Intl.DateTimeFormat('en-GB', { weekday: 'short', day: 'numeric', month: 'short', timeZone: 'UTC' });
const longDay = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'long', year: 'numeric' });
const weekday = new Intl.DateTimeFormat('en-GB', { weekday: 'long' });

export const num = (n: number) => number.format(n);
/** A missing number is shown as missing. */
export const count = (n: number | null) => (n === null ? 'No data' : num(n));
export const plural = (n: number, one: string, many = `${one}s`) => `${num(n)} ${n === 1 ? one : many}`;

/** `2026-12-26` is a UTC day, so it's formatted as one. */
export const day = (iso: string) => dayMonth.format(new Date(`${iso}T00:00:00Z`));
export const span = (from: string, to: string) =>
	from === to ? dayWithName.format(new Date(`${from}T00:00:00Z`)) : `${day(from)} to ${day(to)}`;
export const date = (iso: string) => longDay.format(new Date(iso));

const shortMonth = new Intl.DateTimeFormat('en-GB', { month: 'short', timeZone: 'UTC' });
const longMonth = new Intl.DateTimeFormat('en-GB', { month: 'long', year: 'numeric', timeZone: 'UTC' });
/** `2026-12` */
export const month = (m: string, long = false) => (long ? longMonth : shortMonth).format(new Date(`${m}-01T00:00:00Z`));

/** YouTube counts watch time in minutes. */
export function watched(minutes: number): string {
	if (minutes < 60) return `${num(minutes)} min`;
	const hours = Math.floor(minutes / 60);
	return hours < 10 && minutes % 60 ? `${hours} h ${minutes % 60} min` : `${num(hours)} h`;
}

export function weekNote(w: Week): string {
	if (w.count === null) return 'Not recorded';
	return w.days_recorded < 7 ? `${w.days_recorded} of 7 days recorded` : '';
}

export function ago(iso: string, now: number): string {
	const min = Math.max(0, Math.round((now - Date.parse(iso)) / 60_000));
	if (min < 1) return 'just now';
	if (min < 60) return `${min} min ago`;
	const hours = Math.round(min / 60);
	if (hours < 24) return `${plural(hours, 'hour')} ago`;
	return `${plural(Math.round(hours / 24), 'day')} ago`;
}

const clock = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' });
/** The time of day, on the reader's own clock and in their own style. */
export const time = (iso: string) => clock.format(new Date(iso));

/** Today, Yesterday, a weekday within the last week, or a date, on the reader's own clock. */
export function when(iso: string, now: number): string {
	const midnight = (t: number) => new Date(t).setHours(0, 0, 0, 0);
	const days = Math.round((midnight(now) - midnight(Date.parse(iso))) / 86_400_000);
	if (days <= 0) return 'Today';
	if (days === 1) return 'Yesterday';
	if (days < 7) return weekday.format(new Date(iso));
	return longDay.format(new Date(iso));
}

const shortYear = new Intl.DateTimeFormat('en-GB', { month: 'short', year: 'numeric' });
/** As short as a table needs: Today, Wednesday, 17 Dec, or Aug 2025. */
export function published(iso: string, now: number): string {
	const age = now - Date.parse(iso);
	if (age < 6 * 86_400_000) return when(iso, now);
	return age < 300 * 86_400_000 ? day(iso.slice(0, 10)) : shortYear.format(new Date(iso));
}

export const shortName = (repo: string) => repo.split('/').at(-1) ?? repo;

export function activityText(a: Activity): string {
	const repo = shortName(a.repo);
	switch (a.kind) {
		case 'star':
			return `Star on ${repo}`;
		case 'fork':
			return `Fork of ${repo}`;
		case 'commit':
			return `${plural(a.count, 'commit')} to ${repo}`;
		case 'issue':
			return `Issue on ${repo}`;
		case 'release':
			return `Release of ${repo}`;
	}
}

export function activityDetail(a: Activity): string {
	if (a.kind === 'star' || a.kind === 'fork') return a.actor ? `by ${a.actor}` : '';
	return a.title ?? '';
}

/** Where on GitHub to see it. Built from names, never taken from what someone wrote. */
export function activityUrl(a: Activity): string {
	const base = `https://github.com/${a.repo}`;
	const key = encodeURIComponent(a.key);
	switch (a.kind) {
		case 'star':
			return `${base}/stargazers`;
		case 'fork':
			return `https://github.com/${a.key.split('/').map(encodeURIComponent).join('/')}`;
		case 'commit':
			return a.count === 1 ? `${base}/commit/${key}` : `${base}/commits`;
		case 'issue':
			return `${base}/issues/${key}`;
		case 'release':
			return `${base}/releases/tag/${key}`;
	}
}

const SOURCES: Record<string, string> = {
	't.co': 'X',
	'com.twitter.android': 'X (Android app)',
	'lnkd.in': 'LinkedIn',
	'linkedin.com': 'LinkedIn',
	'com.linkedin.android': 'LinkedIn (Android app)',
	'news.ycombinator.com': 'Hacker News',
	'l.facebook.com': 'Facebook',
	'out.reddit.com': 'Reddit',
	'com.reddit.frontpage': 'Reddit (app)',
	'github.com': 'GitHub'
};
export const sourceName = (referrer: string) => SOURCES[referrer] ?? referrer;

const TRAFFIC: Record<string, string> = {
	ADVERTISING: 'Ads',
	ANNOTATION: 'Notes in videos',
	CAMPAIGN_CARD: 'Campaign cards',
	END_SCREEN: 'End screens',
	EXT_URL: 'Other websites and apps',
	HASHTAGS: 'Hashtag pages',
	LIVE_REDIRECT: 'Live redirects',
	NO_LINK_EMBEDDED: 'Embedded players',
	NO_LINK_OTHER: 'Direct or unknown',
	NOTIFICATION: 'Notifications',
	PLAYLIST: 'Playlists',
	PRODUCT_PAGE: 'Product pages',
	PROMOTED: 'YouTube promotions',
	RELATED_VIDEO: 'Suggested videos',
	SHORTS: 'Shorts feed',
	SHORTS_CONTENT_LINKS: 'Links in Shorts',
	SOUND_PAGE: 'Sound pages',
	SUBSCRIBER: 'Home and subscriptions',
	VIDEO_REMIXES: 'Remixes',
	WATCH_WITH: 'Watch With',
	YT_CHANNEL: 'Channel pages',
	YT_OTHER_PAGE: 'Other YouTube pages',
	YT_SEARCH: 'YouTube search'
};
export const trafficName = (type: string) => TRAFFIC[type] ?? type;

/** Built from the id alone, never from what someone wrote. */
export const videoUrl = (id: string) => `https://www.youtube.com/watch?v=${encodeURIComponent(id)}`;

const dayAndTime = new Intl.DateTimeFormat('en-GB', { weekday: 'short', day: 'numeric', month: 'short' });
/** `Mon 28 Dec, 09:30`, on the reader's own clock */
export const planned = (iso: string) => `${dayAndTime.format(new Date(iso)).replace(',', '')}, ${time(iso)}`;
