import { page } from '$app/state';

/** What a platform's own sign-in page ended with, in words, or nothing. `refused` is for the platform to explain. */
export function signInProblem(name: string, refused: string): string {
	switch (page.url.searchParams.get('sign-in')) {
		case 'declined': return `${name} wasn't given a yes, so nothing changed.`;
		case 'expired': return 'That sign-in took too long or was already used. Please start it again.';
		case 'refused': return refused;
	}
	return '';
}
