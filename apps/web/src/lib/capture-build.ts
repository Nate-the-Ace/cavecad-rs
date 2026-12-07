// The Handbook's screenshot and clip modes (lib/handbook-shot.ts, lib/handbook-clip.ts) and the handles they use run in
// development builds, and in a build made for recording them (VITE_HANDBOOK_CAPTURE=1, set only by
// tools/handbook-clips.mjs, whose frozen build cannot be reloaded halfway through a clip by someone editing the code).
// Never set it for a build people use.

/** True where the capture modes may run. */
export const CAPTURE: boolean = import.meta.env.DEV || import.meta.env.VITE_HANDBOOK_CAPTURE === '1';
