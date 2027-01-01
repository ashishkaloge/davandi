import { BASE, FORMULA, ORIGIN, REPO } from '#lib/address.ts';
import { HOME, PAGES, PRIVACY } from '#lib/site.ts';

export const prerender = true;

const line = (name: string, url: string, note: string) => `- [${name}](${url}): ${note}`;

/** A short map of the site for AI tools, in the form that llmstxt.org describes (version 2.1). */
export function GET() {
	const pages = PAGES.filter((page) => page !== HOME && page !== PRIVACY);
	const text = `# Davandi

> Davandi is a free, open source (AGPL-3.0) social media scheduler that runs on your own Mac. Claude Code, Codex, another AI agent or you write the posts, you approve them, and they go out through each platform's official API. It posts to LinkedIn, Threads, X, Bluesky, Facebook Pages, Instagram and YouTube.

- Posting works on a Mac only, and the Mac has to be awake with Davandi running at the time of a post.
- On an Apple silicon or Intel Mac with Homebrew, run \`brew install ${FORMULA}\` in Terminal, then \`davandi\`. The README also explains how to build from source.
- There is no account with us, no subscription and no server of ours. X charges the user's own developer app for each post.

## Pages

${pages.map((page) => line(page.heading, ORIGIN + BASE + page.path, page.description)).join('\n')}

## Documentation

${[
		line('README', `${REPO}/blob/main/README.md`, 'The full guide to installation, updates, connecting each platform, agents, limits and numbers'),
		line('Agent instructions', `${REPO}/blob/main/skills/davandi/SKILL.md`, 'The writing skill for AI agents'),
		line('Security', `${REPO}/blob/main/SECURITY.md`, 'What the dashboard protects, what it can’t, and how to report a problem')
	].join('\n')}

## More

${[line(PRIVACY.heading, ORIGIN + BASE + PRIVACY.path, PRIVACY.description), line('Contributing', `${REPO}/blob/main/CONTRIBUTING.md`, 'How the code is organised and checked')].join('\n')}
`;
	return new Response(text, { headers: { 'content-type': 'text/plain; charset=utf-8' } });
}
