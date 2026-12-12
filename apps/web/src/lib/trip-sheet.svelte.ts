// Which trip's sheet is open (components/TripSheet.svelte), '' for none. One sheet for the phone and the desktop.
export const tripSheet = $state({ trip: '' });

/** Opens the trip sheet for `trip`. */
export function openTripSheet(trip: string) {
  tripSheet.trip = trip;
}

/** Closes the trip sheet. */
export function closeTripSheet() {
  tripSheet.trip = '';
}
