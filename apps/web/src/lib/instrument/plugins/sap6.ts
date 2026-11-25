// apps/web/src/lib/instrument/plugins/sap6.ts
// The SAP6 (CaveBLE): legs notified, each acknowledged with 0x55 plus its sequence bit.
import { CAVE_BLE_SERVICE, COMMAND_CHARACTERISTIC, Command, LEG_CHARACTERISTIC, NAME_CHARACTERISTIC } from '../caveble.ts';
import { LegLink } from '../link.ts';
import { needChar, needService, type InstrumentPlugin } from '../gatt.ts';

export const sap6Plugin: InstrumentPlugin = {
  apiVersion: 1,
  id: 'sap6',
  label: 'SAP6',
  create(env) {
    const link = new LegLink(env.events, (b) => env.write(Uint8Array.of(b)), 'sap6');
    return {
      reset: () => link.reset(),
      async attach(gatt, slot) {
        const service = await needService(gatt, CAVE_BLE_SERVICE);
        slot.use(await needChar(service, COMMAND_CHARACTERISTIC));
        try {
          const nameChar = await service.characteristic(NAME_CHARACTERISTIC);
          if (nameChar) env.events.frame(`protocol: ${new TextDecoder().decode(await nameChar.read())}`, 'name');
        } catch {
          /* the name is only for the log */
        }
        await (await needChar(service, LEG_CHARACTERISTIC)).subscribe((b) => link.onFrame(b));
        return { canTakeShot: true };
      },
      takeShot: () => Uint8Array.of(Command.TAKE_SHOT),
    };
  },
};
