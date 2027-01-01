import { redirect } from '@sveltejs/kit';

/** Open General from the sidebar and keep older Settings bookmarks working. */
export const load = ({ params }: { params: { rest: string } }) => redirect(307, `/${params.rest || 'general'}`);
