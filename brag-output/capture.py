import argparse
import importlib.util
import json
from pathlib import Path
import secrets

from playwright.sync_api import expect, sync_playwright


ROOT = Path(__file__).resolve().parents[1]
OUTPUT = Path(__file__).resolve().parent
ASSETS = OUTPUT / "composition" / "assets" / "screens"
spec = importlib.util.spec_from_file_location("stockeasy_ui_test", ROOT / "scripts" / "test-ui.py")
helpers = importlib.util.module_from_spec(spec)
spec.loader.exec_module(helpers)


def text(namespace, key, language="fr"):
    return helpers.text(namespace, key, language)


def capture(url):
    ASSETS.mkdir(parents=True, exist_ok=True)
    backend = helpers.Backend(ROOT / "src-tauri" / "target" / "debug" / "examples" / "ui_harness.exe")
    evidence = {"transport": "current Rust in-memory harness", "screens": [], "checks": [], "errors": []}
    try:
        with sync_playwright() as playwright:
            browser = playwright.chromium.launch(channel="chrome", headless=True)
            context = browser.new_context(viewport={"width": 1600, "height": 740}, device_scale_factor=1.5, locale="fr-FR", reduced_motion="reduce")
            page = context.new_page()
            page.on("pageerror", lambda error: evidence["errors"].append(str(error)))
            page.expose_function("stockeasyTestExecute", lambda command, payload: backend.request(command, payload))
            page.add_init_script("""
                if (!localStorage.getItem('stockeasy.language')) localStorage.setItem('stockeasy.language', 'fr');
                globalThis.isTauri = true;
                globalThis.printedDocuments = [];
                document.addEventListener('load', event => {
                    const frame = event.target;
                    if (!(frame instanceof HTMLIFrameElement)) return;
                    if (frame.hasAttribute('sandbox') && !frame.sandbox.contains('allow-same-origin')) return;
                    frame.contentWindow.print = () => {
                        globalThis.printedDocuments.push(frame.contentDocument.documentElement.outerHTML);
                        frame.contentWindow.dispatchEvent(new Event('afterprint'));
                    };
                }, true);
                globalThis.__TAURI_INTERNALS__ = {
                    async invoke(command, args) {
                        if (command !== 'execute') throw new Error('Unexpected capture IPC');
                        const response = await globalThis.stockeasyTestExecute(args.command, args.payload);
                        if (response.error) throw response.error;
                        return response.result;
                    }
                };
            """)

            def button(namespace, key, scope=None):
                return (scope or page).get_by_role("button", name=text(namespace, key), exact=True)

            def label(namespace, key, scope=None):
                container = scope or page
                exact = container.get_by_label(text(namespace, key), exact=True)
                return exact if exact.count() else container.get_by_label(text(namespace, key), exact=False).first

            def snap(name, locator=None):
                expect(page.locator('[aria-busy="true"]:visible')).to_have_count(0)
                expect(page.locator('[role="status"]:visible').filter(has_text=text("common", "loading"))).to_have_count(0)
                expect(page.locator(".alert.error:visible")).to_have_count(0)
                if not page.locator("dialog[open]").count():
                    while page.locator(".toast-region button").count():
                        page.locator(".toast-region button").first.click()
                page.evaluate("document.fonts.ready")
                page.mouse.move(1595, 735)
                target = locator or page
                target.screenshot(path=str(ASSETS / f"{name}.png"), animations="disabled")
                evidence["screens"].append(name)
                print(f"CAPTURE {name}", flush=True)

            def navigate(key):
                button("nav", key, page.locator("aside")).click()
                expect(page.locator('[role="status"]:visible').filter(has_text=text("common", "loading"))).to_have_count(0)
                page.locator("main").evaluate("element => element.scrollTop = 0")

            try:
                page.goto(url)
                expect(page.get_by_role("heading", name=text("setup", "administrator"))).to_be_visible()
                snap("setup")
                password = secrets.token_urlsafe(20)
                label("setup", "username").fill("formation")
                label("setup", "displayName").fill("Équipe Démonstration")
                label("setup", "password").fill(password)
                label("setup", "confirmPassword").fill(password)
                button("setup", "submit").click()
                expect(button("login", "submit")).to_be_visible()
                snap("login")
                label("users", "username").fill("formation")
                label("users", "password").fill(password)
                button("login", "submit").click()
                expect(page.get_by_role("heading", name=text("dashboard", "title"), exact=True)).to_be_visible()
                evidence["checks"].append("first-run setup and login")

                seed = page.evaluate("""async () => {
                    const demo = await import('/src/lib/demo.ts');
                    const { execute } = await import('/src/lib/api.ts');
                    const catalog = await demo.loadDemoData({withStock: true});
                    const settings = await execute('get_settings');
                    await execute('save_settings', {values: {...settings, ...demo.demoCompany, 'company.name': 'Boutique Démonstration'}});
                    const sales = await demo.loadDemoSales();
                    return {catalog, sales};
                }""")
                evidence["seed"] = seed
                assert seed["catalog"]["products"] == 25, seed
                assert seed["sales"]["documents"] > 0, seed
                page.reload()
                expect(page.get_by_role("heading", name=text("dashboard", "title"), exact=True)).to_be_visible()
                snap("dashboard")
                page.get_by_role("button", name="Notifications", exact=False).click()
                expect(page.get_by_role("dialog", name=text("notifications", "heading"))).to_be_visible()
                snap("notifications")
                button("common", "close", page.get_by_role("dialog", name=text("notifications", "heading"))).click()
                navigate("products")
                snap("products")
                evidence["checks"].append("current demo dataset, dashboard, notifications and catalog")

                button("products", "categories", page.locator("main .tabs")).click()
                snap("categories")
                button("products", "priceLevels", page.locator("main .tabs")).click()
                snap("price-levels")
                button("products", "title", page.locator("main .tabs")).click()
                button("products", "new").click()
                product_dialog = page.get_by_role("dialog", name=text("products", "new"))
                label("products", "sku", product_dialog).fill("TUT-001")
                label("products", "name", product_dialog).fill("Cacao en poudre 200 g")
                label("products", "unit", product_dialog).fill("pièce")
                label("products", "category", product_dialog).select_option(label="Épicerie")
                label("products", "cost", product_dialog).fill("120")
                label("products", "tax", product_dialog).fill("19")
                label("products", "minStock", product_dialog).fill("5")
                label("products", "initialStock", product_dialog).fill("24")
                product_dialog.get_by_label(text("setup", "retail"), exact=True).fill("180")
                product_dialog.get_by_label(text("setup", "wholesale"), exact=True).fill("160")
                button("products", "addBarcode", product_dialog).click()
                label("products", "barcode", product_dialog).fill("6139990000012")
                snap("product-editor", product_dialog)
                button("common", "save", product_dialog).click()
                expect(product_dialog).not_to_be_visible()
                created = backend.execute("search_products", {"query": "TUT-001", "limit": 10, "offset": 0})["rows"][0]
                assert created["stockQty"] == 24000
                evidence["checks"].append("product saved with TTC prices, tax, barcode and initial stock")

                navigate("settings")
                snap("settings-company")
                currency_group = page.get_by_role("group", name=text("settings", "currency"), exact=True)
                currency_group.scroll_into_view_if_needed()
                snap("settings-currency", currency_group)
                numbering_group = page.get_by_role("group", name=text("settings", "numbering"), exact=True)
                snap("settings-numbering", numbering_group)
                snap("settings-stock", page.get_by_role("group", name=text("settings", "stock"), exact=True))
                snap("settings-reminders", page.get_by_role("group", name=text("settings", "customers"), exact=True))
                snap("settings-registers", page.get_by_role("group", name=text("settings", "registers"), exact=True))

                navigate("users")
                snap("users")
                button("users", "roles").click()
                page.get_by_role("button", name=f'{text("common", "edit")} {text("setup", "cashierRole")}', exact=True).click()
                role_dialog = page.get_by_role("dialog", name=text("users", "editRole"))
                snap("role-editor", role_dialog)
                button("common", "cancel", role_dialog).click()
                button("users", "title", page.locator("main .tabs")).click()
                button("users", "new").click()
                user_dialog = page.get_by_role("dialog", name=text("users", "new"))
                label("users", "username", user_dialog).fill("caisse.demo")
                label("users", "displayName", user_dialog).fill("Caisse Démonstration")
                label("users", "role", user_dialog).select_option(label=text("setup", "cashierRole"))
                snap("user-editor", user_dialog)
                cashier_password = secrets.token_urlsafe(20)
                label("users", "password", user_dialog).fill(cashier_password)
                label("users", "confirmPassword", user_dialog).fill(cashier_password)
                button("common", "save", user_dialog).click()
                expect(user_dialog).not_to_be_visible()
                assert len(backend.execute("list_users")) == 2
                evidence["checks"].append("cashier user created through role-based administration")

                navigate("customers")
                snap("customers")
                page.get_by_role("button", name=f'{text("common", "edit")} Karim Haddad', exact=True).click()
                customer_dialog = page.get_by_role("dialog", name=text("customers", "edit"))
                snap("customer-editor", customer_dialog)
                button("common", "cancel", customer_dialog).click()
                page.get_by_role("button", name="Karim Haddad", exact=True).click()
                expect(page.get_by_role("heading", name="Karim Haddad", exact=True)).to_be_visible()
                snap("customer-detail")
                button("customers", "debtNew").click()
                debt_dialog = page.get_by_role("dialog")
                debt_dialog.get_by_role("radio", name=text("customers", "theyOweUs"), exact=True).click()
                label("common", "amount", debt_dialog).fill("500")
                label("customers", "debtReason", debt_dialog).fill("Solde antérieur - démonstration")
                snap("debt-editor", debt_dialog)
                button("common", "save", debt_dialog).click()
                expect(debt_dialog).not_to_be_visible()
                debt_row = page.get_by_role("row").filter(has_text="Solde antérieur - démonstration")
                button("customers", "settleCollect", debt_row).click()
                settle_dialog = page.get_by_role("dialog")
                label("common", "amount", settle_dialog).fill("200")
                snap("debt-settlement", settle_dialog)
                button("customers", "settleConfirm", settle_dialog).click()
                expect(settle_dialog).not_to_be_visible()
                customer_id = backend.execute("list_customers", {"query": "Karim Haddad"})["rows"][0]["id"]
                debt = next(item for item in backend.execute("customer_detail", {"id": customer_id})["debts"] if item["reason"] == "Solde antérieur - démonstration")
                assert debt["direction"] == "theyOwe" and debt["settled"] == 20000
                evidence["checks"].append("manual customer receivable 500 DA, partial settlement 200 DA")

                navigate("stock")
                snap("stock")
                label("stock", "lowOnly").check()
                snap("stock-alerts")
                label("stock", "lowOnly").uncheck()
                label("stock", "search").fill("TUT-001")
                page.get_by_role("button", name=f'{text("stock", "adjust")} Cacao en poudre 200 g', exact=True).click()
                adjust_dialog = page.get_by_role("dialog", name=text("stock", "adjust"))
                label("stock", "countedQty", adjust_dialog).fill("23")
                label("stock", "reason", adjust_dialog).fill("Inventaire physique : un sachet endommagé")
                label("stock", "confirmAdjust", adjust_dialog).check()
                snap("stock-adjust", adjust_dialog)
                button("stock", "adjust", adjust_dialog).click()
                expect(adjust_dialog.locator(".alert.success")).to_be_visible()
                snap("stock-adjusted", adjust_dialog)
                adjust_dialog.locator(".dialog-header button").click()
                button("stock", "movements", page.locator("main .tabs")).click()
                snap("stock-movements")
                adjusted = backend.execute("get_product", {"id": created["id"]})
                assert adjusted["stockQty"] == 23000
                evidence["checks"].append("physical inventory adjustment 24 to 23 and movement history")
                navigate("registers")
                snap("registers")
                button("registers", "open").click()
                opening = page.get_by_role("dialog", name=text("registers", "open"), exact=True)
                label("registers", "openingFloat", opening).fill("500")
                snap("register-open", opening)
                button("registers", "open", opening).click()
                expect(opening).not_to_be_visible()
                current = backend.execute("list_registers")[0]["openSession"]
                page.get_by_role("button", name=f'{text("registers", "cashMove")} ', exact=False).click()
                cash_move = page.get_by_role("dialog", name=text("registers", "cashMove"), exact=True)
                label("registers", "amount", cash_move).fill("100")
                label("registers", "reason", cash_move).fill("Exemple : appoint de monnaie")
                snap("cash-move", cash_move)
                button("common", "close", cash_move).first.click()
                navigate("pos")
                snap("pos-empty")
                label("pos", "search").fill("6139990000012")
                label("pos", "search").press("Enter")
                expect(page.locator(".receipt-line")).to_have_count(1)
                snap("pos-cart")
                button("pos", "pay").click()
                payment = page.get_by_role("dialog", name=text("pos", "payment"), exact=True)
                snap("payment", payment)
                payment.get_by_role("radio", name=text("pos", "onAccount"), exact=True).click()
                snap("payment-on-account", payment)
                payment.get_by_role("radio", name=text("pos", "payNow"), exact=True).click()
                label("pos", "received", payment).fill("100")
                button("pos", "addPayment", payment).click()
                expect(payment.get_by_label(text("pos", "received"), exact=True).nth(1)).to_have_value("80.00")
                snap("payment-split", payment)
                button("pos", "complete", payment).click()
                expect(payment).not_to_be_visible()
                expect(page.locator(".sale-complete")).to_be_visible()
                snap("sale-complete")
                assert backend.execute("get_product", {"id": created["id"]})["stockQty"] == 22000
                button("pos", "recentTickets").click()
                recent = page.get_by_role("dialog", name=text("pos", "recentTickets"), exact=True)
                snap("recent-tickets", recent)
                button("pos", "refund", recent).first.click()
                refund = page.get_by_role("dialog", name=text("pos", "refund"), exact=True)
                snap("refund", refund)
                button("pos", "refundConfirm", refund).click()
                expect(refund.locator(".alert.success")).to_be_visible()
                snap("refund-complete", refund)
                assert backend.execute("get_product", {"id": created["id"]})["stockQty"] == 23000
                button("common", "close", refund).first.click()
                if recent.is_visible():
                    button("common", "close", recent).click()
                navigate("registers")
                button("registers", "close").click()
                closing = page.get_by_role("dialog", name=text("registers", "close"), exact=True)
                expect(closing.get_by_text(text("registers", "expectedCash"), exact=True)).not_to_be_visible()
                label("registers", "countedCash", closing).fill("420")
                label("registers", "confirmClose", closing).check()
                snap("register-close", closing)
                button("registers", "close", closing).click()
                expect(closing.locator(".alert.success")).to_be_visible()
                snap("register-closed", closing)
                report = backend.execute("register_report", {"sessionId": current["id"]})
                assert report["expected"] == 42000 and report["difference"] == 0
                button("common", "close", closing).first.click()
                snap("register-report")
                button("common", "back").click()
                button("registers", "history").click()
                snap("register-history")
                evidence["checks"].append("180 DA split sale, full cash refund, restored stock, blind close 420 DA with zero discrepancy")

                navigate("documents")
                snap("documents")
                page.locator(".page-header").get_by_role("combobox").select_option("delivery")
                button("documents", "new").click()
                label("documents", "notes").fill("Livraison de démonstration")
                picker = page.get_by_role("group", name=text("documents", "addLine"), exact=True)
                label("pos", "search", picker).fill("TUT-001")
                label("pos", "search", picker).press("Enter")
                page.get_by_role("button", name=f'{text("common", "add")} Cacao en poudre 200 g', exact=True).click()
                snap("delivery-editor")
                button("common", "save").click()
                expect(button("documents", "print")).to_be_enabled()
                snap("delivery-draft")
                button("documents", "validate").click()
                validation = page.get_by_role("dialog", name=text("documents", "validateConfirm"), exact=True)
                snap("document-validation", validation)
                button("common", "confirm", validation).click()
                conversion = page.get_by_role("button", name=f'{text("documents", "convertTo")} {text("documents", "invoice")}', exact=True)
                expect(conversion).to_be_enabled()
                snap("delivery-validated")
                conversion.click()
                snap("invoice-converted")
                button("documents", "validate").click()
                button("common", "confirm", page.get_by_role("dialog", name=text("documents", "validateConfirm"), exact=True)).click()
                button("documents", "addPayment").click()
                collection = page.get_by_role("dialog", name=text("documents", "addPayment"), exact=True)
                collection.get_by_role("combobox").first.select_option("transfer")
                snap("invoice-payment", collection)
                button("documents", "addPayment", collection).click()
                expect(collection).not_to_be_visible()
                snap("invoice-paid")
                assert backend.execute("get_product", {"id": created["id"]})["stockQty"] == 22000
                evidence["checks"].append("delivery validation, invoice conversion and payment without duplicate stock decrement")
                button("common", "back").click()
                page.locator(".page-header").get_by_role("combobox").select_option("receipt")
                button("documents", "new").click()
                picker = page.get_by_role("group", name=text("documents", "addLine"), exact=True)
                label("pos", "search", picker).fill("TUT-001")
                label("pos", "search", picker).press("Enter")
                page.get_by_role("button", name=f'{text("common", "add")} Cacao en poudre 200 g', exact=True).click()
                snap("receipt-editor")
                button("common", "save").click()
                expect(button("documents", "print")).to_be_enabled()
                button("documents", "validate").click()
                button("common", "confirm", page.get_by_role("dialog", name=text("documents", "validateConfirm"), exact=True)).click()
                expect(button("documents", "validate")).not_to_be_visible()
                snap("receipt-validated")
                assert backend.execute("get_product", {"id": created["id"]})["stockQty"] == 23000
                evidence["checks"].append("goods receipt validation increases stock by one unit")
                navigate("journal")
                snap("journal")
                page.get_by_role("tab", name=text("journal", "daily"), exact=True).click()
                snap("journal-daily")
                button("nav", "activity", page.locator("main")).click()
                expect(page.get_by_role("heading", name=text("activity", "title"), exact=True)).to_be_visible()
                snap("activity")
                navigate("templates")
                snap("templates")
                button("templates", "new").click()
                gallery = page.get_by_role("dialog", name=text("templates", "chooseStart"), exact=True)
                snap("template-gallery", gallery)
                button("documents", "invoice", gallery).click()
                gallery.locator(".gallery .card").nth(1).click()
                expect(button("common", "save")).to_be_enabled()
                snap("template-editor")
                label("templates", "name").fill("Facture Démonstration")
                button("common", "save").click()
                expect(page.get_by_role("heading", name=text("templates", "title"), exact=True)).to_be_visible()
                snap("template-saved")
                evidence["checks"].append("invoice preset saved through visual template editor")
                navigate("preferences")
                snap("preferences")
                page.locator('input[name="theme"][value="nuit"]').check()
                expect(page.locator("html")).to_have_attribute("data-theme", "nuit")
                snap("preferences-dark")
                page.get_by_role("group", name=text("settings", "language"), exact=True).get_by_role("combobox").select_option("ar")
                button("common", "save").click()
                expect(page.locator("html")).to_have_attribute("dir", "rtl")
                page.get_by_role("button", name=text("nav", "dashboard", "ar"), exact=True).click()
                expect(page.get_by_role("heading", name=text("dashboard", "title", "ar"), exact=True)).to_be_visible()
                snap("dashboard-arabic")
                assert backend.execute("session")["language"] == "ar"
                evidence["checks"].append("dark theme and persisted Arabic language with RTL layout")
                assert not evidence["errors"], evidence["errors"]
            except Exception:
                page.screenshot(path=str(OUTPUT / "capture-failure.png"))
                print(page.locator("body").inner_text(), flush=True)
                raise
            finally:
                (OUTPUT / "capture-evidence.json").write_text(json.dumps(evidence, ensure_ascii=False, indent=2), encoding="utf-8")
                context.close()
                browser.close()
    finally:
        backend.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--url", default="http://127.0.0.1:5173")
    capture(parser.parse_args().url)