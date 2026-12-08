import { execute } from './api';

/**
 * Sample shop data for trying the application in development builds.
 * Everything goes through the normal commands, so permissions and validation apply,
 * and running it twice skips what already exists (matched by SKU, name and category name).
 */

interface DemoProduct { sku: string; name: string; category: string; unit: string; price: number; tax: number; cost: number; stock: number; min: number; barcode: string }
interface DemoCustomer { name: string; phone: string; email: string; address: string; nif: string; rc: string; wholesale: boolean }

// Money in minor units (DA × 100), quantities in thousandths, rates in basis points.
const products: DemoProduct[] = [
  { sku: 'EPI-001', name: 'Semoule fine 1 kg', category: 'Épicerie', unit: 'pièce', price: 12000, tax: 900, cost: 9500, stock: 80000, min: 10000, barcode: '6130000000015' },
  { sku: 'EPI-002', name: 'Pâtes spaghetti 500 g', category: 'Épicerie', unit: 'pièce', price: 9000, tax: 900, cost: 6800, stock: 120000, min: 20000, barcode: '6130000000022' },
  { sku: 'EPI-003', name: 'Riz long grain 1 kg', category: 'Épicerie', unit: 'pièce', price: 23000, tax: 900, cost: 18500, stock: 60000, min: 10000, barcode: '6130000000039' },
  { sku: 'EPI-004', name: 'Huile de tournesol 5 L', category: 'Épicerie', unit: 'pièce', price: 65000, tax: 900, cost: 58000, stock: 25000, min: 5000, barcode: '6130000000046' },
  { sku: 'EPI-005', name: 'Sucre blanc 1 kg', category: 'Épicerie', unit: 'pièce', price: 10000, tax: 900, cost: 8500, stock: 90000, min: 15000, barcode: '6130000000053' },
  { sku: 'EPI-006', name: 'Lentilles vrac', category: 'Épicerie', unit: 'kg', price: 30000, tax: 900, cost: 24000, stock: 40000, min: 5000, barcode: '6130000000060' },
  { sku: 'EPI-007', name: 'Concentré de tomate 400 g', category: 'Épicerie', unit: 'pièce', price: 15000, tax: 1900, cost: 11500, stock: 70000, min: 10000, barcode: '6130000000077' },
  { sku: 'EPI-008', name: 'Café moulu 250 g', category: 'Épicerie', unit: 'pièce', price: 42000, tax: 1900, cost: 34000, stock: 35000, min: 6000, barcode: '6130000000084' },
  { sku: 'BOI-001', name: 'Eau minérale 1,5 L', category: 'Boissons', unit: 'pièce', price: 4000, tax: 1900, cost: 2800, stock: 240000, min: 48000, barcode: '6130000000091' },
  { sku: 'BOI-002', name: 'Eau minérale pack 6 × 1,5 L', category: 'Boissons', unit: 'pack', price: 22000, tax: 1900, cost: 16000, stock: 40000, min: 8000, barcode: '6130000000107' },
  { sku: 'BOI-003', name: 'Jus d’orange 1 L', category: 'Boissons', unit: 'pièce', price: 18000, tax: 1900, cost: 13000, stock: 50000, min: 10000, barcode: '6130000000114' },
  { sku: 'BOI-004', name: 'Boisson gazeuse 2 L', category: 'Boissons', unit: 'pièce', price: 15000, tax: 1900, cost: 11000, stock: 60000, min: 12000, barcode: '6130000000121' },
  { sku: 'BOI-005', name: 'Thé vert 200 g', category: 'Boissons', unit: 'pièce', price: 25000, tax: 1900, cost: 19000, stock: 3000, min: 5000, barcode: '6130000000138' },
  { sku: 'LAI-001', name: 'Lait pasteurisé 1 L', category: 'Produits laitiers', unit: 'pièce', price: 2500, tax: 900, cost: 2200, stock: 100000, min: 30000, barcode: '6130000000145' },
  { sku: 'LAI-002', name: 'Yaourt nature × 4', category: 'Produits laitiers', unit: 'pack', price: 16000, tax: 1900, cost: 12000, stock: 45000, min: 10000, barcode: '6130000000152' },
  { sku: 'LAI-003', name: 'Fromage en portions × 16', category: 'Produits laitiers', unit: 'pièce', price: 32000, tax: 1900, cost: 25500, stock: 30000, min: 6000, barcode: '6130000000169' },
  { sku: 'LAI-004', name: 'Beurre doux 250 g', category: 'Produits laitiers', unit: 'pièce', price: 38000, tax: 1900, cost: 31000, stock: 20000, min: 5000, barcode: '6130000000176' },
  { sku: 'BOU-001', name: 'Baguette', category: 'Boulangerie', unit: 'pièce', price: 1500, tax: 0, cost: 1100, stock: 150000, min: 30000, barcode: '6130000000183' },
  { sku: 'BOU-002', name: 'Pain complet', category: 'Boulangerie', unit: 'pièce', price: 4000, tax: 0, cost: 2800, stock: 40000, min: 10000, barcode: '6130000000190' },
  { sku: 'HYG-001', name: 'Savon de Marseille 300 g', category: 'Hygiène', unit: 'pièce', price: 12000, tax: 1900, cost: 8500, stock: 50000, min: 8000, barcode: '6130000000206' },
  { sku: 'HYG-002', name: 'Shampooing 400 ml', category: 'Hygiène', unit: 'pièce', price: 45000, tax: 1900, cost: 35000, stock: 25000, min: 5000, barcode: '6130000000213' },
  { sku: 'HYG-003', name: 'Dentifrice 75 ml', category: 'Hygiène', unit: 'pièce', price: 22000, tax: 1900, cost: 16500, stock: 4000, min: 6000, barcode: '6130000000220' },
  { sku: 'ENT-001', name: 'Liquide vaisselle 1 L', category: 'Entretien', unit: 'pièce', price: 19000, tax: 1900, cost: 14000, stock: 40000, min: 8000, barcode: '6130000000237' },
  { sku: 'ENT-002', name: 'Javel 2 L', category: 'Entretien', unit: 'pièce', price: 14000, tax: 1900, cost: 9800, stock: 35000, min: 8000, barcode: '6130000000244' },
  { sku: 'ENT-003', name: 'Lessive poudre 3 kg', category: 'Entretien', unit: 'pièce', price: 95000, tax: 1900, cost: 78000, stock: 15000, min: 3000, barcode: '6130000000251' },
];

const customers: DemoCustomer[] = [
  { name: 'Karim Haddad', phone: '0550 12 34 56', email: '', address: '12 rue Didouche Mourad, Alger', nif: '', rc: '', wholesale: false },
  { name: 'Amina Boudiaf', phone: '0661 98 76 54', email: 'amina.boudiaf@example.com', address: 'Cité 500 logements, Bab Ezzouar', nif: '', rc: '', wholesale: false },
  { name: 'Yacine Mansouri', phone: '0770 45 67 89', email: '', address: 'Hai El Badr, Kouba', nif: '', rc: '', wholesale: false },
  { name: 'Nadia Cherif', phone: '0555 22 11 00', email: 'n.cherif@example.com', address: 'Boulevard Zighoud Youcef, Oran', nif: '', rc: '', wholesale: false },
  { name: 'Superette El Amel', phone: '023 45 67 80', email: 'contact@elamel.example.com', address: 'Zone d’activité, Rouiba', nif: '000216001234567', rc: '16/00-1234567B21', wholesale: true },
  { name: 'Café Les Platanes', phone: '021 63 22 41', email: '', address: 'Place des Martyrs, Alger', nif: '000216007654321', rc: '16/00-7654321A19', wholesale: true },
  { name: 'Restaurant Le Golfe', phone: '031 92 15 30', email: 'achats@legolfe.example.com', address: 'Rue Larbi Ben M’hidi, Constantine', nif: '000225004561237', rc: '25/00-4561237B20', wholesale: true },
  { name: 'Hôtel Les Oasis', phone: '029 88 40 12', email: '', address: 'Avenue de l’Indépendance, Ghardaïa', nif: '000247009876543', rc: '47/00-9876543B18', wholesale: true },
];

interface Level { id: number; name: string; isDefault: boolean; position: number }

export interface DemoResult { categories: number; products: number; customers: number; skipped: number }

export async function loadDemoData(options: { withStock: boolean }): Promise<DemoResult> {
  const result: DemoResult = { categories: 0, products: 0, customers: 0, skipped: 0 };
  const levels = await execute<Level[]>('list_price_levels');
  const retail = levels.find(level => level.isDefault) ?? levels[0];
  const wholesale = levels.find(level => level.id !== retail?.id);

  const categories = await execute<{ id: number; name: string }[]>('list_categories');
  const categoryIds = new Map(categories.map(category => [category.name, category.id]));
  for (const name of new Set(products.map(product => product.category))) {
    if (categoryIds.has(name)) continue;
    const { id } = await execute<{ id: number }>('save_category', { id: null, name });
    categoryIds.set(name, id); result.categories++;
  }

  for (const product of products) {
    const existing = await execute<{ rows: { sku: string }[] }>('search_products', { query: product.sku, categoryId: null, includeInactive: true, limit: 10, offset: 0 });
    if (existing.rows.some(row => row.sku === product.sku)) { result.skipped++; continue; }
    const prices = levels.map(level => ({
      priceLevelId: level.id,
      price: level.id === wholesale?.id ? Math.round(product.price * 0.92 / 500) * 500 : product.price,
    }));
    await execute('save_product', {
      id: null, sku: product.sku, name: product.name, unit: product.unit, taxRate: product.tax, cost: product.cost,
      minStock: product.min, active: true, categoryId: categoryIds.get(product.category) ?? null, prices, barcodes: [product.barcode],
      initialStock: options.withStock ? product.stock : null,
    });
    result.products++;
  }

  for (const customer of customers) {
    const existing = await execute<{ rows: { name: string }[] }>('list_customers', { query: customer.name, limit: 20, offset: 0 });
    if (existing.rows.some(row => row.name === customer.name)) { result.skipped++; continue; }
    await execute('save_customer', {
      id: null, name: customer.name, phone: customer.phone, email: customer.email, address: customer.address,
      nif: customer.nif, nis: '', rc: customer.rc, ai: '', active: true,
      priceLevelId: customer.wholesale ? wholesale?.id ?? null : null,
    });
    result.customers++;
  }
  return result;
}

export const demoCompany: Record<string, string> = {
  'company.name': 'Supérette Essalam',
  'company.address': '24 avenue de l’ALN, Hussein Dey, Alger',
  'company.phone': '023 77 45 10',
  'company.email': 'contact@essalam.example.com',
  'company.nif': '000216009988776',
  'company.rc': '16/00-9988776B22',
};
