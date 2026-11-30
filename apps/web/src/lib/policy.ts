// The privacy policy people agree to before using CaveCAD. One source: the gate (PolicyGate.svelte) shows it and
// `npm run gen:privacy` writes it to public/privacy.html (checked by tests/policy.check.ts).
// Change the text => bump POLICY_VERSION so everyone is asked to agree again.

export const POLICY_VERSION = '1';
export const POLICY_DATE = '30 November 2026';

export interface PolicySection {
  /** Empty for the opening paragraph. */
  heading: string;
  paragraphs?: string[];
  bullets?: string[];
}

export const POLICY: PolicySection[] = [
  { heading: '', paragraphs: ["CaveCAD is a cave survey mapping app at cavecad.com, run by Nathan Schonegg. Contact: support@cavecad.com."] },
  {
    heading: 'If you use CaveCAD without an account',
    paragraphs: ['Your caves, your name and your colour stay in this browser on this device. Nothing is sent to CaveCAD. Clearing your browser data deletes them, so export a cave to keep a copy.'],
  },
  {
    heading: 'If you have an account (invited members)',
    paragraphs: ["Your caves are stored on CaveCAD's server and synced to your devices, so you can keep working offline. Only people you give a seat in a cave's room can open it. The server's admins can technically read everything stored on it, including each cave's surveys, sketches, scans and its entrance coordinates."],
  },
  {
    heading: 'What the server knows about members',
    bullets: [
      'Your name and email, from the Google account you sign in with, or the email you enter to get a sign-in code.',
      'The name and colour you choose to show others.',
      'Your caves, including entrance coordinates, and the history of edits made to them.',
      'Who invited you, your role, when you joined and when you were last seen.',
    ],
    paragraphs: ['It is used only to let you sign in and to run CaveCAD. It is not sold, shared or used for advertising.'],
  },
  {
    heading: 'Signing in with Google',
    paragraphs: ['CaveCAD asks Google only for your name and email address. It does not see your Google password, and it does not read your Gmail, Drive or anything else in your Google account through this sign-in.'],
  },
  {
    heading: 'Leaving',
    paragraphs: ['Write to support@cavecad.com to have your account and everything the server knows about you removed. Caves on your own devices and drives are not affected.'],
  },
  { heading: 'Changes', paragraphs: ['If this policy changes in a way that matters, you will be asked to agree again before you continue.'] },
];
