// Intake's wire protocol keeps string states; stored transfers use this
// machine union. The stepping deployment accepts the old rows until the
// bounded, resumable backfill has converted them without changing any IDs.
import { v, type Infer } from 'convex/values';
import { steppingFor } from './stepping';

export const intakeTransferStateV = v.union(
  v.object({ kind: v.literal('preparing'), receiptId: v.optional(v.id('intakeMessages')) }),
  v.object({ kind: v.literal('finalized'), receiptId: v.id('intakeMessages') }),
  v.object({ kind: v.literal('cancelled'), receiptId: v.optional(v.id('intakeMessages')) }),
);
export type IntakeTransferState = Infer<typeof intakeTransferStateV>;
export type LegacyIntakeTransferState = IntakeTransferState['kind'];

export function transferStateOf(row: { state: IntakeTransferState | LegacyIntakeTransferState; receiptId?: import('./_generated/dataModel').Id<'intakeMessages'> }): IntakeTransferState {
  if (typeof row.state !== 'string') return row.state;
  if (row.state === 'finalized') {
    if (!row.receiptId) throw new Error('Finalized transfer is missing its receipt.');
    return { kind: 'finalized', receiptId: row.receiptId };
  }
  return { kind: row.state, ...(row.receiptId ? { receiptId: row.receiptId } : {}) };
}

// Old receipt pointers move into the machine state in the staged backfill.
export function legacyTransferFields(): Record<never, never> {
  return steppingFor('intakeTransferState') ? { receiptId: v.optional(v.id('intakeMessages')) } : {};
}

export function transferStateField(): typeof intakeTransferStateV {
  // Like requiredUnlessStepping: the machine is off while this wider
  // validator admits both old and converted rows for the backfill.
  return (steppingFor('intakeTransferState')
    ? v.union(v.literal('preparing'), v.literal('finalized'), v.literal('cancelled'), intakeTransferStateV)
    : intakeTransferStateV) as typeof intakeTransferStateV;
}
