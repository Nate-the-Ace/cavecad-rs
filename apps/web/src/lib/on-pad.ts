import { isMobile } from './deliver-file';
import { isDesktop } from './desktop';
import { phone } from './phone.svelte';

/** True in the iPad app at an iPad's size: the shelf is the way in and each job fills the screen (spec
 *  2026-12-31-ipad-app-scope-design). An iPad browser keeps the website's interface; a phone-sized window the phone's. */
export const onPad = (): boolean => isDesktop() && isMobile() && !phone.on;
