// apps/web/src/lib/instrument/plugins/x1.ts
// The Cavway X1: write on 0002, packets notified on 0003, each one acknowledged.
import { X1Command, X1_NOTIFY, X1_SERVICE, X1_WRITE, command } from '../cavway.ts';
import { X1Link } from '../link.ts';
import { needChar, needService, type InstrumentPlugin } from '../gatt.ts';

export const x1Plugin: InstrumentPlugin = {
  apiVersion: 1,
  id: 'x1',
  label: 'Cavway X1',
  create(env) {
    const link = new X1Link(env.events, (bytes) => env.write(bytes), 'x1');
    return {
      reset: () => link.reset(),
      async attach(gatt, slot) {
        const service = await needService(gatt, X1_SERVICE);
        slot.use(await needChar(service, X1_WRITE));
        const notify = await needChar(service, X1_NOTIFY);
        await notify.subscribe((b) => link.onFrame(b));
        return { canTakeShot: true };
      },
      takeShot: () => command(X1Command.TRIGGER),
    };
  },
};
