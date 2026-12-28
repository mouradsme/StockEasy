/** A5 is printed landscape: a half A4 sheet, 210 × 148 mm. */
export type Paper = 'A4' | 'A5' | '80mm';
export type DocumentKind = 'ticket' | 'delivery' | 'invoice' | 'credit' | 'receipt';
export type PrintLanguage = 'fr' | 'en' | 'ar';
export type Alignment = 'left' | 'center' | 'right';
export type CompanyField = 'name' | 'address' | 'phone' | 'email' | 'taxId' | 'nif' | 'nis' | 'rc' | 'ai';
export type CustomerField = CompanyField | 'code';
export type LineColumn = 'sku' | 'name' | 'qty' | 'unit' | 'unitPrice' | 'discount' | 'taxRate' | 'totalHt' | 'totalTax' | 'totalTtc';
export type TotalField = 'totalHt' | 'totalTax' | 'totalTtc' | 'paid' | 'due';
export type Block =
  | { type: 'company'; fields?: CompanyField[]; align?: Alignment }
  | { type: 'heading'; text?: string; align?: Alignment }
  | { type: 'customer'; fields?: CustomerField[] }
  | { type: 'lines'; columns?: LineColumn[]; framed?: boolean }
  | { type: 'totals'; fields?: TotalField[]; words?: boolean }
  | { type: 'text'; content: string; align?: Alignment }
  | { type: 'footer'; content?: string; align?: Alignment }
  /** "Client : NAME" on the left, the date on the right. */
  | { type: 'party' }
  /** The customer's account balance on the left, the document number on the right. */
  | { type: 'balance' }
  /** Number of lines on the left, the boxed amount to pay on the right. */
  | { type: 'summary' };

export interface Template {
  version?: 1;
  paper: Paper;
  margins: { top: number; right: number; bottom: number; left: number };
  blocks: Block[];
}

export interface PrintLine {
  id?: number;
  productId?: number;
  sku: string;
  name: string;
  unit: string;
  measure?: number;
  qty: number;
  unitPrice: number;
  discount: number;
  taxRate: number;
  totalHt: number;
  totalTax: number;
  totalTtc: number;
  /** Extra text printed after the name, such as the pieces behind a computed quantity. */
  detail?: string;
}

export interface PrintDocument {
  id?: number;
  kind: DocumentKind | 'zreport';
  status: 'draft' | 'validated' | 'cancelled';
  number: string | null;
  date: string;
  customerId?: number | null;
  priceLevelId?: number;
  discount?: number;
  totalHt: number;
  totalTax: number;
  totalTtc: number;
  paid: number;
  lines: PrintLine[];
  note?: string;
}

export interface PrintData {
  document: PrintDocument;
  company: Record<string, string>;
  customer?: Record<string, unknown> | null;
}

export interface RegisterReport {
  expected: number;
  counted: number | null;
  difference: number | null;
  session: {
    id: number; registerId: number; userId: number; openingFloat: number; openedAt: string;
    closedAt: string | null; closedBy: number | null; expectedCash: number; countedCash: number | null;
    difference: number | null; note: string;
  };
  payments: { method: string; amount: number }[];
  cashMovements: { id: number; kind: 'in' | 'out'; amount: number; reason: string; userId: number; createdAt: string }[];
  sales: { count: number; totalHt: number; totalTax: number; totalTtc: number };
  refunds: { count: number; totalHt: number; totalTax: number; totalTtc: number };
}