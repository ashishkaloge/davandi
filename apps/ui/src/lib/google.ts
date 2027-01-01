import type { GoogleClient, YouTubeStatus } from './api';

const PROBLEMS: Record<string, string> = {
	declined: "Google wasn't given a yes, so nothing changed.",
	expired: 'That sign-in took too long or was already used. Please start it again.'
};
/** What went wrong when Google sent the reader back here, or nothing. */
export function googleProblem(url: { searchParams: { get(name: string): string | null } }, y: YouTubeStatus | undefined): string {
	const came = url.searchParams.get('problem') ?? '';
	return (came === 'refused' ? y?.sign_in_problem : PROBLEMS[came]) ?? '';
}

/** Google's page for a project that only its maker uses, so nobody has to review it. */
export const GOOGLE_APP = 'https://console.cloud.google.com/auth/overview/personal';
export const DATA_API = 'https://console.cloud.google.com/marketplace/product/google/youtube.googleapis.com';

/** The app in the file that Google gives out for one on a computer. */
export async function googleClient(file: File): Promise<GoogleClient> {
	let client: GoogleClient | undefined;
	try {
		client = JSON.parse(await file.text()).installed;
	} catch {
		// Not the file from Google, which the next line says.
	}
	if (!client?.client_id) throw new Error("That isn't the file for a desktop app. Its name starts with client_secret.");
	return { client_id: client.client_id, client_secret: client.client_secret };
}
