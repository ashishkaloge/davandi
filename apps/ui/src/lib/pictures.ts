import { api } from './api.ts';
import { mediaUrl } from './posts.svelte.ts';

/** Davandi's own limits for a file, in bytes. */
export const MAX_PICTURE = 8 * 1024 ** 2;
export const MAX_VIDEO = 1024 ** 3;
/** No platform shows a picture larger than this. */
const LONGEST = 2_000;

/** The same picture in fewer bytes, or as it is when it already fits. */
export async function shrink(picture: Blob, most: number): Promise<Blob> {
	if (picture.size <= most) return picture;
	const drawn = await createImageBitmap(picture);
	const scale = Math.min(1, LONGEST / Math.max(drawn.width, drawn.height));
	const canvas = new OffscreenCanvas(Math.round(drawn.width * scale), Math.round(drawn.height * scale));
	const on = canvas.getContext('2d')!;
	// A JPEG has no see-through parts, which would turn black.
	on.fillStyle = 'white';
	on.fillRect(0, 0, canvas.width, canvas.height);
	on.drawImage(drawn, 0, 0, canvas.width, canvas.height);
	for (const quality of [0.92, 0.85, 0.75, 0.6]) {
		const copy = await canvas.convertToBlob({ type: 'image/jpeg', quality });
		if (copy.size <= most) return copy;
	}
	throw new Error('This picture stays too big. Save a smaller one and try again.');
}

const made = new Map<string, Promise<string>>();

/** A saved picture for a platform with a lower limit. The other platforms keep the original. */
export function fitting(file: string, most: number): Promise<string> {
	const key = `${most} ${file}`;
	const known = made.get(key);
	if (known) return known;
	const copy = (async () => {
		const answer = await fetch(mediaUrl(file));
		// One that is gone is for Davandi to say, when the draft is saved.
		if (!answer.ok) return file;
		const picture = await answer.blob();
		const small = await shrink(picture, most);
		return small === picture ? file : (await api.addMedia(small)).file;
	})();
	made.set(key, copy);
	copy.catch(() => made.delete(key));
	return copy;
}
