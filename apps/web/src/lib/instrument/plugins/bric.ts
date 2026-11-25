// apps/web/src/lib/instrument/plugins/bric.ts
// The BRIC4 and BRIC5: three indications make a shot; commands are ASCII words written with a response.
import { BRIC_CONTROL, BRIC_CONTROL_SERVICE, BRIC_ERRORS, BRIC_MEASURE_SERVICE, BRIC_META, BRIC_PRIMARY, BricCommand, commandBytes } from '../bric.ts';
import { BricLink } from '../link.ts';
import { needChar, needService, type InstrumentPlugin } from '../gatt.ts';

export const bricPlugin: InstrumentPlugin = {
  apiVersion: 1,
  id: 'bric',
  label: 'BRIC',
  create(env) {
    const link = new BricLink(env.events, 'bric');
    return {
      reset: () => link.reset(),
      flush: () => link.flush(),
      async attach(gatt, slot) {
        const service = await needService(gatt, BRIC_MEASURE_SERVICE);
        for (const [uuid, kind] of [[BRIC_PRIMARY, 'primary'], [BRIC_META, 'meta'], [BRIC_ERRORS, 'errors']] as const) {
          await (await needChar(service, uuid)).subscribe((b) => link.onFrame(kind, b));
        }
        try {
          const control = await needService(gatt, BRIC_CONTROL_SERVICE);
          slot.use(await needChar(control, BRIC_CONTROL), true);
          return { canTakeShot: true };
        } catch {
          return { canTakeShot: false }; // shots still arrive; it just cannot be told to fire
        }
      },
      takeShot: () => commandBytes(BricCommand.SHOT),
    };
  },
};
