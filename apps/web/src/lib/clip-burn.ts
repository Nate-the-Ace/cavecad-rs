// A shared copy of a clip with its direction drawn into the picture (asked for when sharing from the CaveCAD apps). The
// clip plays once, unseen, into a canvas that draws each frame and the overlay (clip-overlay.ts); a MediaRecorder
// records the canvas and the clip's sound. It takes as long as the clip. The clip in the cave is never changed.
import { trackAt, trueHeading, type ClipTrack } from './clip-track';
import { drawDirection } from './clip-overlay';

/** The copy with direction drawn in: its bytes and its type (MP4 where the web view records it, else WebM). */
export async function burnDirection(clip: Blob, track: ClipTrack, declination: number | null, onProgress?: (part: number) => void): Promise<{ blob: Blob; ext: 'mp4' | 'webm' }> {
  const url = URL.createObjectURL(clip);
  const video = document.createElement('video');
  video.src = url;
  video.playsInline = true;
  await new Promise<void>((resolve, reject) => {
    video.onloadedmetadata = () => resolve();
    video.onerror = () => reject(new Error('The clip could not be read.'));
  });
  const canvas = document.createElement('canvas');
  canvas.width = video.videoWidth;
  canvas.height = video.videoHeight;
  const g = canvas.getContext('2d');
  if (!g) throw new Error('This app cannot draw the clip.');
  const audio = new AudioContext();
  const sound = audio.createMediaStreamDestination();
  audio.createMediaElementSource(video).connect(sound); // the sound goes to the copy, not the speaker
  const stream = new MediaStream([...canvas.captureStream(30).getVideoTracks(), ...sound.stream.getAudioTracks()]);
  const mime = ['video/mp4', 'video/webm;codecs=vp9,opus', 'video/webm'].find((m) => MediaRecorder.isTypeSupported(m)) ?? '';
  const rec = new MediaRecorder(stream, mime ? { mimeType: mime, videoBitsPerSecond: 5_000_000 } : undefined);
  const parts: Blob[] = [];
  rec.ondataavailable = (e) => {
    if (e.data.size) parts.push(e.data);
  };
  const stopped = new Promise<void>((resolve) => (rec.onstop = () => resolve()));
  const draw = () => {
    g.drawImage(video, 0, 0, canvas.width, canvas.height);
    const a = trackAt(track, video.currentTime);
    drawDirection(g, canvas.width, canvas.height, trueHeading(a.heading, declination), a.tilt);
    onProgress?.(video.duration ? video.currentTime / video.duration : 0);
    if (!video.ended) requestAnimationFrame(draw);
  };
  const ended = new Promise<void>((resolve) => (video.onended = () => resolve()));
  rec.start(1000);
  await video.play();
  draw();
  await ended;
  rec.stop();
  await stopped;
  await audio.close();
  URL.revokeObjectURL(url);
  const type = rec.mimeType || mime || 'video/webm';
  return { blob: new Blob(parts, { type }), ext: type.includes('mp4') ? 'mp4' : 'webm' };
}
