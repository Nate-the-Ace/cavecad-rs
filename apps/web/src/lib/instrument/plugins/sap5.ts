// apps/web/src/lib/instrument/plugins/sap5.ts
// The SAP5: 8-byte DistoX packets notified on 0002, nothing to acknowledge.
import { SAP5_NOTIFY, SAP5_SERVICE, SAP5_WRITE } from '../sap5.ts';
import { Sap5Link } from '../link.ts';
import { needChar, needService, type InstrumentPlugin } from '../gatt.ts';

export const sap5Plugin: InstrumentPlugin = {
  apiVersion: 1,
  id: 'sap5',
  label: 'SAP5',
  create(env) {
    const link = new Sap5Link(env.events, 'sap5');
    return {
      reset: () => link.reset(),
      async attach(gatt, slot) {
        const service = await needService(gatt, SAP5_SERVICE);
        await (await needChar(service, SAP5_NOTIFY)).subscribe((b) => link.onFrame(b));
        slot.use(await service.characteristic(SAP5_WRITE));
        return { canTakeShot: false };
      },
    };
  },
};
