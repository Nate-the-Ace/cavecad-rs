// Whether this device has any network at all. In Airplane Mode (or with no signal and no Wi-Fi) the phone reports
// navigator.onLine === false: nothing can reach the server, so nothing should try on a timer. The 'online' event
// says when it may be back. (onLine true only means some network is up, not that the server can be reached.)

/** True when the device says it has no network at all (Airplane Mode, or no signal and no Wi-Fi). */
export const noNetwork = (): boolean => typeof navigator !== 'undefined' && navigator.onLine === false;
