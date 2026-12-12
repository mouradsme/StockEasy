import { integer, roundDiv } from '../../lib/money';

export type PurchaseStatus = 'draft' | 'ordered' | 'received' | 'cancelled';

export interface Supplier {
  id: number; name: string; phone: string; address: string; nif: string; rc: string; note: string; active: boolean;
  owed: number; products?: number; lastPurchase?: string | null;
}

export interface PurchaseLine {
  id?: number; productId: number; sku: string; name: string; unit: string; qty: number; unitCost: number; total?: number; stockQty?: number;
}

export interface SupplierPayment { id: number; amount: number; method: string; note: string; createdAt: string; number?: string }

export interface Purchase {
  id: number; number: string | null; supplierId: number; supplierName: string; supplierPhone: string; supplierAddress: string;
  status: PurchaseStatus; date: string; total: number; note: string; paid: number;
  createdAt: string; orderedAt: string | null; receivedAt: string | null; cancelledAt: string | null;
  lines: PurchaseLine[]; payments: SupplierPayment[];
}

export interface PurchaseRow {
  id: number; number: string | null; supplierId: number; supplierName: string; status: PurchaseStatus;
  date: string; total: number; paid: number; lineCount: number; receivedAt: string | null;
}

export interface Suggestion {
  productId: number; sku: string; name: string; unit: string; cost: number; stockQty: number; threshold: number;
  onOrder: number; suggested: number; supplierId: number | null; supplierName: string | null;
}

/** A purchase prepared outside the editor (for example from the restock list), not yet saved. */
export interface PurchaseDraft { supplierId: number | null; lines: PurchaseLine[] }

export const statusTone: Record<PurchaseStatus, string> = { draft: '', ordered: 'warning', received: 'success', cancelled: 'danger' };

/** Line total in minor units, rounded like the backend: cost × qty / 1000. */
export function lineTotal(line: Pick<PurchaseLine, 'qty' | 'unitCost'>): number {
  return integer(roundDiv(BigInt(line.unitCost) * BigInt(line.qty), 1000n));
}
