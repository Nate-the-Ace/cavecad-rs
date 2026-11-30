// `can('rooms')` for components and registries; reactive because it reads the account state.
import { account } from './account.svelte';
import { capabilitiesFor, type Capability } from './capabilities';

export const can = (c: Capability): boolean => capabilitiesFor(account.phase, account.member?.role).has(c);
