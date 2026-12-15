// Opening the user window from elsewhere (Settings › About's Send feedback…, the update bar's Download…). Its own module so
// callers need not import UserMenu.svelte (which imports the settings sections, which include Settings › About).

/** The user window's tabs. */
export type UserMenuTab = 'account' | 'options' | 'feedback' | 'big' | 'admin';

/** Open the user window on one of its tabs (UserMenu listens for `cavecad:open-user`). */
export function openUserMenu(tab: UserMenuTab = 'account'): void {
  dispatchEvent(new CustomEvent('cavecad:open-user', { detail: tab }));
}
