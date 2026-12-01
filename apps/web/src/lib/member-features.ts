// The one list of what an invited account unlocks. It is shown on the Request invite page and nowhere else:
// free users are never told about member features anywhere else in the app (no teasers, no locks).
// Add the classroom line when classrooms ship (plan 4).
export interface MemberFeature {
  title: string;
  text: string;
}

export const MEMBER_FEATURES: MemberFeature[] = [
  { title: 'Caves on the CaveCAD server', text: 'Keep caves on the server and open them on any of your devices, with scans stored alongside.' },
  { title: 'Rooms and shared editing', text: 'Edit a cave at the same time as other people you invite.' },
];
