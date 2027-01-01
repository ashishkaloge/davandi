import type { Component } from 'svelte';
import type { PlatformId } from '../places.ts';
import Bluesky from './Bluesky.svelte';
import Facebook from './Facebook.svelte';
import Instagram from './Instagram.svelte';
import LinkedIn from './LinkedIn.svelte';
import Threads from './Threads.svelte';
import X from './X.svelte';
import YouTube from './YouTube.svelte';

/** How to connect each platform that Davandi posts to. One without a card can't be connected yet. */
export const CONNECT: Partial<Record<PlatformId, Component<{ again?: boolean; account?: string; onconnected?: () => void }>>> = {
	youtube: YouTube,
	linkedin: LinkedIn,
	threads: Threads,
	x: X,
	bluesky: Bluesky,
	instagram: Instagram,
	facebook: Facebook
};
