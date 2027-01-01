import { call, send, type Post, type Version } from './api.ts';

export const publishers = ['threads', 'linkedin', 'bluesky', 'x'] as const;
export const sources = ['github', 'youtube'] as const;
export type Source = typeof sources[number];
export type Publisher = typeof publishers[number];
export type Published = Version & { platform: Publisher; account: string; sent_at: string };

export function publishedPosts(list: Post[]) {
	return list.flatMap((p) => p.versions).filter((v): v is Published =>
		publishers.some((p) => p === v.platform) &&
		(v.status === 'sent' || v.status === 'partly') && !!v.sent_at && !!v.account && !!v.social_ready
	).sort((a, b) => Date.parse(b.sent_at) - Date.parse(a.sent_at) || b.id - a.id);
}

type Outcome = 'sent' | 'uncertain' | null;
export interface Incoming {
	id: string;
	parent: string | null;
	author: string;
	text: string;
	at: string | null;
	own: boolean;
	can_reply: boolean;
	reply_status: Outcome;
	like_status: Outcome;
}

export interface Sample {
	at: string;
	views: number | null;
	impressions: number | null;
	likes: number | null;
	replies: number | null;
	shares: number | null;
}

export interface History {
	latest: Sample | null;
	day: Sample | null;
	week: Sample | null;
}

export type Action = { target: string } & ({ action: 'like' } | { action: 'reply'; text: string });
export interface Conversation { comments: Incoming[]; checked_at: string }

/** Counts stay on their own platform. A missing count never contributes a zero. */
export function figures(platform: Publisher, samples: Sample[]) {
	const linkedin = platform === 'linkedin';
	const impressions = linkedin || platform === 'x';
	function total(field: keyof Omit<Sample, 'at'>) {
		const known = samples.map((s) => s[field]).filter((n) => n != null);
		return known.length ? known.reduce((a, b) => a + b) : null;
	}
	return [
		{ label: impressions ? 'Impressions' : 'Views', value: total(impressions ? 'impressions' : 'views') },
		{ label: linkedin ? 'Reactions' : 'Likes', value: total('likes') },
		{ label: linkedin ? 'Comments' : 'Replies', value: total('replies') },
		{ label: platform === 'x' || platform === 'bluesky' ? 'Reposts' : 'Shares', value: total('shares') }
	];
}

export interface SourceComment {
	author: string;
	text: string;
	at: string;
	url: string;
	context?: string;
}

const request = (confirmed: boolean) => send('POST', confirmed ? { confirm_x_cost: true } : {});

export const social = {
	performance: (query: URLSearchParams) => call<PerformanceReport>(`/performance?${query}`),
	latest: () => call<Record<number, Sample>>('/insights'),
	comments: (source: Source, target: string) =>
		call<{ comments: SourceComment[] }>(`/${source}/comments`, send('POST', { target })),
	conversation: (id: number, confirmed = false) => call<Conversation>(`/versions/${id}/conversation`, request(confirmed)),
	engage: (id: number, action: Action) => call<{ status: 'sent' }>(`/versions/${id}/engage`, send('POST', action)),
	insights: (id: number, refresh = false, confirmed = false) => call<History>(`/versions/${id}/insights`, refresh ? request(confirmed) : undefined)
};

export type PerformanceMetric = Exclude<keyof Sample, 'at'>;
export type Reading = keyof History;
type SavedCount = { at: string; value: number | null } | null;
export interface PerformancePost extends Record<Reading, SavedCount> {
	version_id: number;
	sent_at: string;
	change_day_to_week: number | null;
}
export interface PerformanceAccount {
	platform: Publisher;
	account: string;
	published: number;
	coverage: Record<Reading | 'paired', number>;
	recommendation: string;
	top_posts: PerformancePost[];
	other_posts: PerformancePost[];
}
export interface PerformanceReport {
	from: string | null;
	to: string | null;
	metric: PerformanceMetric;
	reading: Reading;
	accounts: PerformanceAccount[];
}
