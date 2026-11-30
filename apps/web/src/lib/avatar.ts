// A member's picture: any image a person picks is cropped to a square and made a small JPEG here, so what goes to
// the server (members.ts AVATAR_MAX) is a few kB whatever the camera made.

/** The side of the square kept, in pixels (sharp at the 40 px the account window shows, on a 3x screen). */
export const AVATAR_PX = 128;

/** The middle square of a `w` × `h` image: `[x, y, side]`. */
export function centreSquare(w: number, h: number): [number, number, number] {
  const side = Math.min(w, h);
  return [Math.round((w - side) / 2), Math.round((h - side) / 2), side];
}

/** Makes the picture to keep from an image file: its middle square, `AVATAR_PX` across, as a JPEG data URL. */
export async function avatarFromFile(file: Blob): Promise<string> {
  const bmp = await createImageBitmap(file);
  const [x, y, side] = centreSquare(bmp.width, bmp.height);
  const c = document.createElement('canvas');
  c.width = c.height = AVATAR_PX;
  const g = c.getContext('2d');
  if (!g) throw new Error('no-canvas');
  g.fillStyle = '#fff'; // a transparent picture gets a white background, not black
  g.fillRect(0, 0, AVATAR_PX, AVATAR_PX);
  g.imageSmoothingQuality = 'high';
  g.drawImage(bmp, x, y, side, side, 0, 0, AVATAR_PX, AVATAR_PX);
  bmp.close();
  for (const q of [0.85, 0.7, 0.5]) {
    const url = c.toDataURL('image/jpeg', q);
    if (url.length <= 50_000) return url;
  }
  throw new Error('too-big');
}

/** Initials for a name: the first letters of its first and last words. */
export function initials(name: string): string {
  const w = name.trim().split(/\s+/).filter(Boolean);
  return ((w[0]?.[0] ?? '?') + (w.length > 1 ? w[w.length - 1][0] : '')).toUpperCase();
}
