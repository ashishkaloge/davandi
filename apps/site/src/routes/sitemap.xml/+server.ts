import { BASE, ORIGIN } from '#lib/address.ts';
import { PAGES } from '#lib/site.ts';

export const prerender = true;

export function GET() {
	const entries = PAGES.map((page) => `\t<url><loc>${ORIGIN}${BASE}${page.path}</loc><lastmod>${page.updated}</lastmod></url>`);
	const xml = `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${entries.join('\n')}\n</urlset>\n`;
	return new Response(xml, { headers: { 'content-type': 'application/xml' } });
}
