// How another person's pointer looks on a canvas: a small arrow in their colour with their name, and their picture
// in the name tag when they chose one.

const pictures = new Map<string, HTMLImageElement>();
/** Their picture, ready to draw (null while it loads, or when there is none). */
function picture(src: string | null | undefined): HTMLImageElement | null {
  if (!src || typeof Image === 'undefined') return null;
  let im = pictures.get(src);
  if (!im) {
    im = new Image();
    im.src = src;
    pictures.set(src, im);
  }
  return im.complete && im.naturalWidth > 0 ? im : null;
}

/** Draws a remote pointer with its tip at (x, y). */
export function drawCursor(g: CanvasRenderingContext2D, x: number, y: number, name: string, color: string, avatar: string | null = null): void {
  g.save();
  g.lineJoin = 'round';
  g.fillStyle = color;
  g.strokeStyle = '#ffffff';
  g.lineWidth = 1.5;
  g.beginPath();
  g.moveTo(x, y);
  g.lineTo(x + 5, y + 16);
  g.lineTo(x + 8, y + 10);
  g.lineTo(x + 15, y + 9);
  g.closePath();
  g.fill();
  g.stroke();
  const pic = picture(avatar);
  if (name || pic) {
    g.font = '600 11px system-ui, sans-serif';
    const face = pic ? 16 : 0; // the picture sits at the left of the tag
    const w = (name ? g.measureText(name).width + 10 : 2) + (pic ? face + 2 : 0);
    g.fillStyle = color;
    g.beginPath();
    g.roundRect(x + 14, y + 14, w, 20, 10);
    g.fill();
    if (pic) {
      g.save();
      g.beginPath();
      g.arc(x + 16 + face / 2, y + 24, face / 2, 0, Math.PI * 2);
      g.clip();
      g.drawImage(pic, x + 16, y + 16, face, face);
      g.restore();
    }
    if (name) {
      g.fillStyle = '#ffffff';
      g.textBaseline = 'middle';
      g.fillText(name, x + 19 + (pic ? face + 2 : 0), y + 24.5);
    }
  }
  g.restore();
}
