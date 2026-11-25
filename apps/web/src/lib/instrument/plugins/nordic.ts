// apps/web/src/lib/instrument/plugins/nordic.ts
// A Nordic UART instrument whose name is not known: listen on both characteristics and tell by the packets
// (8 bytes: SAP5; longer: X1).
import { SAP5_NOTIFY } from '../sap5.ts';
import { X1Command, X1_NOTIFY, X1_SERVICE, X1_WRITE, command } from '../cavway.ts';
import { Sap5Link, X1Link } from '../link.ts';
import { needService, type InstrumentPlugin } from '../gatt.ts';

export const nordicPlugin: InstrumentPlugin = {
  apiVersion: 1,
  id: 'nus',
  label: 'Nordic UART instrument',
  create(env) {
    const x1 = new X1Link(env.events, (b) => env.write(b), 'x1');
    const sap5 = new Sap5Link(env.events, 'sap5');
    let sawX1 = false;
    const route = (b: Uint8Array) => {
      if (b.length === 8) sap5.onFrame(b, 'sap5');
      else {
        if (!sawX1) env.setKind('x1'); // a packet of an X1's length: that is what it is
        sawX1 = true;
        x1.onFrame(b);
      }
    };
    return {
      reset() {
        x1.reset();
        sap5.reset();
        sawX1 = false;
      },
      async attach(gatt, slot) {
        const service = await needService(gatt, X1_SERVICE);
        for (const uuid of [SAP5_NOTIFY, X1_NOTIFY]) {
          const c = await service.characteristic(uuid);
          if (c && (c.props.includes('notify') || c.props.includes('indicate'))) await c.subscribe(route);
        }
        slot.use(await service.characteristic(X1_WRITE));
        return { canTakeShot: false };
      },
      takeShot: () => (sawX1 ? command(X1Command.TRIGGER) : null),
    };
  },
};
