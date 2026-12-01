// Whether the Request invite page is showing, and the address to start it with.
export const requestInviteUi = $state({
  open: false,
  email: '',
  show(email = '') {
    this.email = email;
    this.open = true;
  },
  hide() {
    this.open = false;
  },
});
