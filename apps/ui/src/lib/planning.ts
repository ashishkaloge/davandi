import type { PostStatus, Version } from './api.ts';
import { posts } from './posts.svelte.ts';

export function paused(v: Version, source = posts): boolean {
	const health = source.rules?.health;
	const key = source.account(v)?.key;
	return !!health && (health.paused || health.accounts.some((a) => a.paused && a.platform === v.platform && a.key === key));
}

export interface DuplicateMatch {
	post_id: number;
	version_id: number;
	at: string | null;
	status: PostStatus;
	similarity: 'same' | 'similar';
}
