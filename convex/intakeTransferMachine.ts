// Authentication and completeness checks stay in intakeFiles/intakeConsumer;
// the machine enforces which transfer lifecycle moves those callers can make.
import { defineMachine } from '@convex-dev/state-machines';
import { appSchema } from './schema';
import { unlessStepping } from './stepping';
import { v } from 'convex/values';

export const intakeTransfer = unlessStepping('intakeTransferState', () => defineMachine(
  appSchema,
  {
    name: 'intakeTransfer',
    table: 'intakeTransfers',
    field: 'state',
    description: 'Private attachment blocks upload, become a durable receipt, or are cancelled and cleaned up before reuse.',
    callers: { intake: 'The authenticated intake functions check client ownership, manifests, leases and completion before sending events.' },
    events: { intake: { PREPARE: {}, FINALIZE: { receiptId: v.id('intakeMessages') }, CANCEL: {}, RESET: {}, DISCARD: {} } },
    states: {
      start: { on: { PREPARE: { to: 'preparing', effect: 'prepare', description: 'An authenticated client starts a validated attachment manifest.' } } },
      preparing: {
        description: 'Blocks may be uploaded; no delivery receipt exists yet.',
        on: {
          FINALIZE: { to: 'finalized', effect: 'finalize', description: 'All declared blocks exist and a durable receipt has been created atomically.' },
          CANCEL: { to: 'cancelled', effect: 'cancel', description: 'The client cancels an unfinalized upload and schedules block cleanup.' },
        },
      },
      finalized: {
        description: 'A durable receipt exists; files remain until local delivery is confirmed or explicitly ignored.',
        on: { DISCARD: { to: 'cancelled', effect: 'cancel', description: 'The administrator ignores the undelivered receipt and schedules cleanup.' } },
      },
      cancelled: {
        description: 'The blocks are being removed; the same manifest can be reused only after cleanup.',
        on: {
          RESET: { to: 'preparing', effect: 'reset', description: 'Cleanup finished and the authenticated client retries the identical manifest.' },
          CANCEL: { description: 'A repeated cancellation remains cancelled without creating another receipt.' },
          DISCARD: { description: 'An ignored receipt remains cancelled while cleanup is retried.' },
        },
      },
    },
  },
  {
    callers: { intake: () => true },
    effects: {
      prepare: async () => ({ kind: 'preparing' as const }),
      finalize: async (_ctx, { event }) => ({ kind: 'finalized' as const, receiptId: event.receiptId }),
      cancel: async (_ctx, { state }) => ({ kind: 'cancelled' as const, ...(state.receiptId ? { receiptId: state.receiptId } : {}) }),
      reset: async (_ctx, { state }) => ({ kind: 'preparing' as const, ...(state.receiptId ? { receiptId: state.receiptId } : {}) }),
    },
  },
));
