import argparse
import json
import os
from pathlib import Path
import secrets
import subprocess
from threading import Lock

from playwright.sync_api import expect, sync_playwright


ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "test-results"


def text(namespace, key, language="en"):
    catalog = json.loads((ROOT / "src" / "langs" / language / f"{namespace}.json").read_text(encoding="utf-8"))
    return catalog[key]


class Backend:
    def __init__(self, executable):
        self.process = subprocess.Popen(
            [str(executable)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, encoding="utf-8", cwd=ROOT,
        )
        self.lock = Lock()
        self.sequence = 0

    def request(self, command, payload=None):
        with self.lock:
            self.sequence += 1
            self.process.stdin.write(json.dumps({"id": self.sequence, "command": command, "payload": payload or {}}) + "\n")
            self.process.stdin.flush()
            response = json.loads(self.process.stdout.readline())
            assert response["id"] == self.sequence
            return response

    def execute(self, command, payload=None):
        response = self.request(command, payload)
        assert "error" not in response, response.get("error")
        return response["result"]

    def close(self):
        self.process.stdin.close()
        try:
            self.process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.process.terminate()
            self.process.wait(timeout=5)


def check_wizard_without_registers(page):
    wizard = page.locator("dialog.wizard")
    wizard.get_by_role("button", name=text("wizard", "start"), exact=True).click()
    wizard.get_by_role("button", name=text("common", "next"), exact=True).click()
    expect(wizard.get_by_role("heading", name=text("wizard", "title_money"), exact=True)).to_be_visible()
    wizard.get_by_role("button", name=text("common", "next"), exact=True).click()
    expect(wizard.get_by_role("heading", name=text("wizard", "title_sellingNoRegisters"), exact=True)).to_be_visible()
    expect(wizard.get_by_role("switch", name=text("settings", "autoRegister"))).to_have_count(0)


def run_without_registers(page, backend):
    """Sells and refunds with no till anywhere."""
    def no_till():
        expect(page.get_by_role("button", name=text("nav", "registers"), exact=True)).to_have_count(0)
        expect(page.locator(".register-pill")).to_have_count(0)

    no_till()
    level = backend.execute("list_price_levels")[0]["id"]
    backend.execute("save_product", {"sku": "UI-1", "name": "Test coffee", "unit": "U", "taxRate": 1900, "cost": 50, "minStock": 0,
        "active": True, "categoryId": None, "barcodes": [], "prices": [{"priceLevelId": level, "price": 11900}], "initialStock": 10000})
    page.get_by_role("button", name=text("nav", "pos"), exact=True).click()
    page.locator(".product-tile", has_text="Test coffee").click()
    expect(page.get_by_role("button", name=text("pos", "openRegister"))).to_have_count(0)
    page.get_by_role("button", name=text("pos", "pay"), exact=True).click()
    payment = page.get_by_role("dialog", name=text("pos", "payment"), exact=True)
    payment.get_by_label(text("pos", "received"), exact=True).fill("119.00")
    payment.get_by_role("button", name=text("pos", "complete"), exact=True).click()
    expect(page.locator(".sale-complete")).to_be_visible()
    page.screenshot(path=str(OUTPUT / "no-registers-sale.png"))
    page.get_by_role("button", name=text("pos", "recentTickets"), exact=True).click()
    recent = page.get_by_role("dialog", name=text("pos", "recentTickets"), exact=True)
    recent.get_by_role("button", name=text("pos", "refund"), exact=True).click()
    refund = page.get_by_role("dialog", name=text("pos", "refund"), exact=True)
    refund.get_by_role("button", name=text("pos", "refundConfirm"), exact=True).click()
    expect(refund.locator(".alert.success")).to_be_visible()
    assert backend.execute("search_products", {"query": "Test coffee", "limit": 1, "offset": 0})["rows"][0]["stockQty"] == 10000
    page.reload()
    page.get_by_role("button", name=text("nav", "settings"), exact=True).click()
    page.get_by_role("tab", name=text("settings", "tab_salesNoRegisters"), exact=True).click()
    expect(page.get_by_role("switch", name=text("settings", "autoRegister"))).to_have_count(0)
    page.get_by_role("button", name=text("nav", "templates"), exact=True).click()
    expect(page.get_by_role("heading", name=text("templates", "title"), exact=True)).to_be_visible()
    expect(page.get_by_text(text("registers", "report"), exact=True)).to_have_count(0)
    assert "zreport" not in {row["kind"] for row in backend.execute("list_templates", {"kind": None})}
    no_till()
    print("PASS no-registers: sale, refund, settings and templates without a till")


def run_without_login(page, backend, no_registers=False):
    """The no-login build: straight into the owner account, and no trace of a sign-in."""
    def no_sign_in():
        expect(page.locator("input[type=password]")).to_have_count(0)
        expect(page.get_by_role("button", name=text("login", "submit"), exact=True)).to_have_count(0)
        expect(page.get_by_role("button", name=text("common", "logout"), exact=True)).to_have_count(0)

    expect(page.get_by_role("heading", name=text("setup", "ownerTitle"))).to_be_visible()
    expect(page.get_by_role("button", name=text("setup", "accountsMode"))).to_have_count(0)
    expect(page.get_by_role("button", name=text("common", "back"), exact=True)).to_have_count(0)
    no_sign_in()
    page.screenshot(path=str(OUTPUT / "no-login-setup.png"), full_page=True)
    page.get_by_label(text("setup", "ownerName"), exact=True).fill("Test owner")
    page.get_by_role("button", name=text("setup", "submit"), exact=True).click()
    expect(page.locator("dialog.wizard")).to_be_visible()
    if no_registers:
        check_wizard_without_registers(page)
    backend.execute("save_settings", {"values": {"setup.wizardDone": "1"}})
    page.reload()  # a later start of the app
    expect(page.get_by_role("heading", name=text("dashboard", "title"), exact=True)).to_be_visible()
    no_sign_in()
    expect(page.get_by_role("button", name=text("nav", "users"), exact=True)).to_have_count(0)
    page.screenshot(path=str(OUTPUT / "no-login-shell.png"))
    page.evaluate("location.hash = '/users'")
    page.wait_for_timeout(300)
    expect(page.get_by_text(text("users", "requireSignIn"), exact=True)).to_have_count(0)
    page.get_by_role("button", name=text("nav", "settings"), exact=True).click()
    page.get_by_role("tab", name=text("settings", "preferences")).click()
    expect(page.get_by_role("heading", name=text("settings", "pref_language"), exact=True)).to_be_visible()
    expect(page.get_by_role("heading", name=text("settings", "pref_account"), exact=True)).to_have_count(0)
    no_sign_in()
    assert backend.execute("session")["displayName"] == "Test owner"
    print("PASS no-login: setup, restart and no sign-in anywhere")


def run(url, executable, no_login=False, no_registers=False):
    OUTPUT.mkdir(exist_ok=True)
    backend = Backend(executable)
    try:
        no_login = no_login or no_registers  # the published no-registers version has no sign-in either
        status = backend.execute("setup_status")
        script = "test:ui:build" + (":no-registers" if no_registers else ":no-login" if no_login else "")
        assert (status.get("noLogin", False), status.get("noRegisters", False)) == (no_login, no_registers), \
            f"The test harness is another build: run npm run {script}"
        with sync_playwright() as playwright:
            browser = playwright.chromium.launch(channel=os.environ.get("STOCKEASY_BROWSER", "chrome"), headless=True)
            page = browser.new_page(viewport={"width": 1440, "height": 1000})
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.expose_function("stockeasyTestExecute", lambda command, payload: backend.request(command, payload))
            page.add_init_script("""
                try { if (!localStorage.getItem('stockeasy.language')) localStorage.setItem('stockeasy.language', 'en'); } catch {}  // not in sandboxed frames (print preview)
                globalThis.isTauri = true;
                globalThis.printedDocuments = [];
                document.addEventListener('load', event => {
                    const frame = event.target;
                    if (!(frame instanceof HTMLIFrameElement)) return;
                    try { frame.contentWindow.print = () => {
                        globalThis.printedDocuments.push(frame.contentDocument.documentElement.outerHTML);
                        frame.contentWindow.dispatchEvent(new Event('afterprint'));
                    }; } catch {}  // the app's print preview frame is sandboxed
                }, true);
                globalThis.__TAURI_INTERNALS__ = {
                    async invoke(command, args) {
                        if (command === 'list_printers') return [{ name: 'Test printer', isDefault: true }];
                        if (command === 'print_silent') { globalThis.printedDocuments.push(args.html); return null; }
                        if (command !== 'execute') throw new Error('Unexpected test IPC: ' + command);
                        const response = await globalThis.stockeasyTestExecute(args.command, args.payload);
                        if (args.command === 'pos_checkout' && globalThis.holdCheckout) {
                            await new Promise(resolve => { globalThis.releaseCheckout = resolve; });
                        }
                        if (response.error) throw response.error;
                        return response.result;
                    }
                };
            """)
            try:
                page.goto(url)
                if no_login:
                    run_without_login(page, backend, no_registers)
                    if no_registers:
                        run_without_registers(page, backend)
                    assert not errors, errors
                    return
                expect(page.get_by_role("heading", name=text("setup", "howTitle"))).to_be_visible()  # first: with or without sign-in
                page.get_by_role("button", name=text("setup", "accountsMode")).click()
                expect(page.get_by_role("heading", name=text("setup", "administrator"))).to_be_visible()
                page.screenshot(path=str(OUTPUT / "setup.png"), full_page=True)
                password = secrets.token_urlsafe(20)
                page.get_by_label(text("setup", "username"), exact=True).fill("ui-admin")
                page.get_by_label(text("setup", "displayName"), exact=True).fill("Test administrator")
                page.get_by_label(text("setup", "password"), exact=True).fill(password)
                page.get_by_label(text("setup", "confirmPassword"), exact=True).fill(password)
                page.get_by_role("button", name=text("setup", "submit"), exact=True).click()
                expect(page.get_by_role("button", name=text("login", "submit"), exact=True)).to_be_visible()
                page.get_by_label(text("login", "username"), exact=True).select_option("ui-admin")  # a dropdown of names
                page.get_by_label(text("login", "password"), exact=True).fill(password)
                page.get_by_role("button", name=text("login", "submit"), exact=True).click()
                wizard = page.locator("dialog.wizard")
                expect(wizard.get_by_role("heading", name=text("wizard", "title_welcome"), exact=True)).to_be_visible()  # first start opens the setup wizard
                page.screenshot(path=str(OUTPUT / "wizard-welcome.png"))
                wizard.get_by_role("button", name=text("wizard", "start"), exact=True).click()
                wizard.get_by_label(text("settings", "companyName"), exact=True).fill("UI Test Shop")
                wizard.get_by_role("button", name=text("common", "next"), exact=True).click()
                expect(wizard.get_by_role("heading", name=text("wizard", "title_money"), exact=True)).to_be_visible()
                wizard.get_by_role("button", name=text("common", "next"), exact=True).click()
                expect(wizard.get_by_role("switch", name=text("settings", "autoRegister"))).to_be_checked()
                page.wait_for_timeout(400)
                page.screenshot(path=str(OUTPUT / "wizard-till.png"))
                wizard.get_by_role("button", name=text("common", "next"), exact=True).click()
                expect(wizard.get_by_role("heading", name=text("wizard", "title_catalog"), exact=True)).to_be_visible()
                wizard.get_by_role("button", name=text("common", "next"), exact=True).click()
                wizard.get_by_role("button", name=text("common", "next"), exact=True).click()
                wizard.get_by_role("button", name=text("wizard", "finish"), exact=True).click()
                expect(wizard.get_by_role("heading", name=text("wizard", "title_done"), exact=True)).to_be_visible()
                assert backend.execute("get_settings")["company.name"] == "UI Test Shop"
                assert backend.execute("get_settings")["setup.wizardDone"] == "1"
                kinds = {row["kind"] for row in backend.execute("list_templates", {"kind": None})}
                assert kinds == {"ticket", "invoice", "delivery", "credit", "receipt", "zreport"}, kinds  # one template per kind of document
                wizard.get_by_role("button", name=text("wizard", "startSelling"), exact=True).click()
                expect(wizard).to_have_count(0)
                expect(page.get_by_role("heading", name=text("pos", "title"), exact=True)).to_be_visible()
                page.get_by_role("button", name=text("nav", "dashboard"), exact=True).click()
                expect(page.get_by_role("heading", name=text("dashboard", "title"), exact=True)).to_be_visible()
                page.screenshot(path=str(OUTPUT / "dashboard-empty.png"), full_page=True)
                page.get_by_role("button", name=text("nav", "pos"), exact=True).click()
                expect(page.get_by_role("heading", name=text("pos", "title"), exact=True)).to_be_visible()
                print("PASS setup, wizard and login")

                page.get_by_role("button", name=text("nav", "settings"), exact=True).click()
                page.get_by_role("tab", name=text("settings", "tab_stock")).click()
                barcodes = page.get_by_role("switch", name=text("settings", "useBarcodes"))
                expect(barcodes).not_to_be_checked()
                barcodes.check()
                page.wait_for_timeout(400)
                page.screenshot(path=str(OUTPUT / "settings-stock.png"), full_page=True)
                page.get_by_role("tab", name=text("settings", "tab_sales")).click()
                automatic = page.get_by_role("switch", name=text("settings", "autoRegister"))
                expect(automatic).to_be_checked()  # the till runs by itself by default
                automatic.uncheck()  # the next steps exercise the manual till
                page.get_by_role("tab", name=text("settings", "tab_money")).click()
                page.get_by_label(text("settings", "defaultTax"), exact=True).fill("19.00")  # new products only ask for the essentials
                page.get_by_role("button", name=text("settings", "save"), exact=True).click()
                expect(page.get_by_text(text("settings", "saved"))).to_be_visible()
                page.screenshot(path=str(OUTPUT / "settings-money.png"), full_page=True)

                page.get_by_role("button", name=text("nav", "products"), exact=True).click()
                page.get_by_role("button", name=text("products", "new"), exact=True).click()
                expect(page.get_by_label(text("products", "tax"), exact=True)).to_have_count(0)
                page.get_by_label(text("products", "name"), exact=True).fill("Test coffee")
                page.get_by_text(text("supply", "moreDetails"), exact=True).click()
                page.get_by_label(text("products", "unit"), exact=True).select_option("U")
                page.get_by_label(text("products", "initialStock"), exact=True).fill("10.000")
                page.get_by_label(text("setup", "retail"), exact=True).fill("119.00")
                page.get_by_role("button", name=text("products", "addBarcode"), exact=True).click()
                page.get_by_label(text("products", "barcode"), exact=True).fill("1234567890123")
                page.get_by_role("button", name=text("common", "save"), exact=True).click()
                expect(page.get_by_role("cell", name="Test coffee U", exact=True)).to_be_visible()
                products = backend.execute("search_products", {"query": "Test coffee", "limit": 10, "offset": 0})
                assert products["rows"][0]["sku"] == "P00001" and products["rows"][0]["taxRate"] == 1900
                assert products["rows"][0]["stockQty"] == 10000
                print("PASS product and initial stock")

                automatic_session = backend.execute("list_registers")[0]["openSession"]
                assert automatic_session is not None  # opened by itself at sign-in
                backend.execute("register_close", {"sessionId": automatic_session["id"], "countedCash": 0})
                page.get_by_role("button", name=text("nav", "registers"), exact=True).click()
                select = page.get_by_role("button", name=f'{text("registers", "select")} Register 1', exact=True)
                expect(select).to_be_disabled()  # the default register is selected automatically
                page.get_by_role("button", name=text("registers", "open"), exact=True).click()
                dialog = page.get_by_role("dialog", name=text("registers", "open"), exact=True)
                dialog.get_by_label(text("registers", "openingFloat"), exact=True).fill("500.00")
                dialog.get_by_role("button", name=text("registers", "open"), exact=True).click()
                expect(dialog).not_to_be_visible()
                page.get_by_role("button", name=text("nav", "pos"), exact=True).click()
                page.get_by_label(text("pos", "search"), exact=True).fill("1234567890123")
                page.get_by_label(text("pos", "search"), exact=True).press("Enter")
                expect(page.locator(".receipt-line")).to_have_count(1)
                page.get_by_role("button", name=text("pos", "pay"), exact=True).click()
                payment = page.get_by_role("dialog", name=text("pos", "payment"), exact=True)
                payment.get_by_label(text("pos", "received"), exact=True).fill("50.00")
                payment.get_by_role("button", name=text("pos", "addPayment"), exact=True).click()
                expect(payment.get_by_label(text("pos", "received"), exact=True).nth(1)).to_have_value("69.00")
                page.evaluate("globalThis.holdCheckout = true")
                payment.get_by_role("button", name=text("pos", "complete"), exact=True).click()
                expect(payment.get_by_role("button", name=text("common", "close"), exact=True)).to_be_disabled()
                page.keyboard.press("Escape")
                expect(payment).to_be_visible()
                page.wait_for_function("typeof globalThis.releaseCheckout === 'function'")
                page.evaluate("globalThis.releaseCheckout()")
                expect(payment).not_to_be_visible()
                expect(page.locator(".sale-complete")).to_be_visible()
                ticket = backend.execute("pos_recent_tickets", {"limit": 1})[0]
                document = backend.execute("get_document", {"id": ticket["id"]})
                assert document["totalTtc"] == 11900 and document["totalHt"] == 10000
                assert backend.execute("get_product", {"id": products["rows"][0]["id"]})["stockQty"] == 9000
                page.screenshot(path=str(OUTPUT / "pos-desktop.png"), full_page=True)
                assert not errors, errors
                print("PASS barcode, register opening and split-payment checkout")

                current = backend.execute("list_registers")[0]["openSession"]
                page.get_by_role("button", name=text("pos", "recentTickets"), exact=True).click()
                recent = page.get_by_role("dialog", name=text("pos", "recentTickets"), exact=True)
                recent.get_by_role("button", name=text("pos", "refund"), exact=True).click()
                refund = page.get_by_role("dialog", name=text("pos", "refund"), exact=True)
                refund.get_by_role("button", name=text("pos", "refundConfirm"), exact=True).click()
                expect(refund.locator(".alert.success")).to_be_visible()
                preview = page.get_by_role("dialog", name=text("printer", "previewTitle"), exact=True)
                expect(preview.get_by_label(text("printer", "printer"), exact=True)).to_have_value("Test printer")
                preview.get_by_role("button", name=text("printer", "printNow"), exact=True).click()
                expect(preview).not_to_be_visible()
                expect(refund).to_have_attribute("aria-busy", "false")
                assert backend.execute("get_product", {"id": products["rows"][0]["id"]})["stockQty"] == 10000
                printed = page.evaluate("globalThis.printedDocuments")
                assert len(printed) == 1 and "Test coffee" in printed[0]
                refund.get_by_role("button", name=text("common", "close"), exact=True).first.click()
                if recent.is_visible():
                    recent.get_by_role("button", name=text("common", "close"), exact=True).click()
                print("PASS full cash refund, stock restoration and credit-note HTML")

                page.get_by_role("button", name=text("nav", "registers"), exact=True).click()
                page.get_by_role("button", name=text("registers", "close"), exact=True).click()
                closing = page.get_by_role("dialog", name=text("registers", "close"), exact=True)
                expect(closing.get_by_text(text("registers", "expectedCash"), exact=True)).not_to_be_visible()
                closing.get_by_label(text("registers", "countedCash"), exact=True).fill("431.00")
                closing.get_by_label(text("registers", "confirmClose"), exact=True).check()
                closing.get_by_role("button", name=text("registers", "close"), exact=True).click()
                expect(closing.locator(".alert.success")).to_be_visible()
                report = backend.execute("register_report", {"sessionId": current["id"]})
                assert report["expected"] == 43100 and report["counted"] == 43100 and report["difference"] == 0
                assert report["sales"]["count"] == 1 and report["refunds"]["count"] == 1
                assert backend.execute("list_registers")[0]["openSession"] is None
                closing.get_by_role("button", name=text("common", "close"), exact=True).first.click()
                print("PASS blind register close and reconciled sales/refunds report")
                page.get_by_role("button", name=text("nav", "documents"), exact=True).click()
                page.locator(".page-header").get_by_role("combobox").select_option("delivery")
                page.get_by_role("button", name=text("documents", "new"), exact=True).click()
                page.get_by_label(text("documents", "notes"), exact=True).fill("Unsaved document test")
                page.once("dialog", lambda dialog: dialog.dismiss())
                page.get_by_role("button", name=text("nav", "settings"), exact=True).click()
                expect(page.get_by_label(text("documents", "notes"), exact=True)).to_have_value("Unsaved document test")
                page.once("dialog", lambda dialog: dialog.dismiss())
                page.evaluate("location.hash = '/settings'")
                page.wait_for_function("location.hash === '#/documents'")
                expect(page.get_by_label(text("documents", "notes"), exact=True)).to_have_value("Unsaved document test")
                print("PASS unsaved document navigation guards")
                product_picker = page.get_by_role("group", name=text("documents", "addLine"), exact=True)
                product_picker.get_by_label(text("pos", "search"), exact=True).fill("Test coffee")
                product_picker.get_by_label(text("pos", "search"), exact=True).press("Enter")
                page.get_by_role("button", name=f'{text("common", "add")} Test coffee', exact=True).click()
                page.get_by_role("button", name=text("common", "save"), exact=True).click()
                expect(page.get_by_role("button", name=text("documents", "print"), exact=True)).to_be_enabled()
                delivery = backend.execute("list_documents", {"kind": "delivery", "limit": 10, "offset": 0})["rows"][0]
                assert delivery["status"] == "draft" and delivery["number"] is None
                assert backend.execute("get_product", {"id": products["rows"][0]["id"]})["stockQty"] == 10000
                page.get_by_role("button", name=text("documents", "validate"), exact=True).click()
                page.get_by_role("dialog", name=text("documents", "validateConfirm"), exact=True).get_by_role("button", name=text("common", "confirm"), exact=True).click()
                conversion = page.get_by_role("button", name=f'{text("documents", "convertTo")} {text("documents", "invoice")}', exact=True)
                expect(conversion).to_be_enabled()
                assert backend.execute("get_product", {"id": products["rows"][0]["id"]})["stockQty"] == 9000
                conversion.click()
                page.get_by_role("button", name=text("documents", "validate"), exact=True).click()
                page.get_by_role("dialog", name=text("documents", "validateConfirm"), exact=True).get_by_role("button", name=text("common", "confirm"), exact=True).click()
                page.get_by_role("button", name=text("documents", "addPayment"), exact=True).click()
                invoice_payment = page.get_by_role("dialog", name=text("documents", "addPayment"), exact=True)
                invoice_payment.get_by_role("combobox").first.select_option("transfer")
                invoice_payment.get_by_role("button", name=text("documents", "addPayment"), exact=True).click()
                expect(invoice_payment).not_to_be_visible()
                invoice = backend.execute("list_documents", {"kind": "invoice", "limit": 10, "offset": 0})["rows"][0]
                assert invoice["status"] == "validated" and invoice["paid"] == 11900
                assert invoice["sourceDocumentId"] == delivery["id"]
                assert backend.execute("get_product", {"id": products["rows"][0]["id"]})["stockQty"] == 9000
                print("PASS draft, delivery validation, invoice conversion and transfer payment")
                page.get_by_role("button", name=text("nav", "settings"), exact=True).click()
                page.get_by_role("tab", name=text("settings", "preferences")).click()
                expect(page.get_by_role("heading", name=text("settings", "pref_look"), exact=True)).to_be_visible()
                page.locator('.choice-card:has(input[value="nuit"])').click()
                expect(page.locator("html")).to_have_attribute("data-theme", "nuit")
                page.wait_for_timeout(400)  # let the colour transition finish
                page.screenshot(path=str(OUTPUT / "preferences-look.png"), full_page=True)
                page.locator('.choice-card:has(input[value="ar"])').click()  # applies and saves at once
                expect(page.locator("html")).to_have_attribute("lang", "ar")
                expect(page.locator("html")).to_have_attribute("dir", "rtl")
                for _ in range(50):  # the language is saved on the account in the background
                    if backend.execute("session")["language"] == "ar": break
                    page.wait_for_timeout(100)
                assert backend.execute("session")["language"] == "ar"
                page.get_by_role("button", name=text("nav", "pos", "ar"), exact=True).click()
                page.get_by_label(text("pos", "search", "ar"), exact=True).fill("1234567890123")
                page.get_by_label(text("pos", "search", "ar"), exact=True).press("Enter")
                expect(page.locator(".receipt-line")).to_have_count(1)
                for width in (320, 375, 768, 1024, 1440):
                    page.set_viewport_size({"width": width, "height": 1000})
                    page.wait_for_function("document.documentElement.scrollWidth <= innerWidth + 1")
                    if width in (320, 1440):
                        page.screenshot(path=str(OUTPUT / f"pos-ar-{width}.png"), full_page=True)
                page.get_by_role("button", name=text("nav", "settings", "ar"), exact=True).click()
                page.get_by_role("tab", name=text("settings", "preferences", "ar")).click()
                page.locator('.choice-card:has(input[value="clair"])').click()
                page.locator('.choice-card:has(input[value="en"])').click()
                expect(page.locator("html")).to_have_attribute("dir", "ltr")
                expect(page.locator("html")).to_have_attribute("data-theme", "clair")
                page.get_by_role("button", name=text("nav", "pos"), exact=True).click()
                for width in (320, 375, 768, 1024, 1440):
                    page.set_viewport_size({"width": width, "height": 1000})
                    page.wait_for_function("document.documentElement.scrollWidth <= innerWidth + 1")
                    if width == 375:
                        page.screenshot(path=str(OUTPUT / "pos-en-375.png"), full_page=True)
                print("PASS themes, saved language, RTL and LTR layouts at five viewport widths")
                page.set_viewport_size({"width": 1440, "height": 1000})
                page.get_by_role("button", name=text("nav", "customers"), exact=True).click()
                expect(page.get_by_text(text("customers", "cardDebtors"), exact=True)).to_be_visible()  # how many customers still owe money
                page.wait_for_timeout(400)
                page.screenshot(path=str(OUTPUT / "customers-cards.png"))
                assert not errors, errors
            except Exception:
                page.screenshot(path=str(OUTPUT / "failure.png"), full_page=True)
                print(page.locator("body").inner_text())
                print("Browser errors:", errors)
                raise
            finally:
                browser.close()
    finally:
        backend.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--url", default="http://127.0.0.1:1420")
    parser.add_argument("--backend", type=Path, default=ROOT / "src-tauri" / "target" / "debug" / "examples" / "ui_harness.exe")
    parser.add_argument("--no-login", action="store_true", help="test the build without sign-in")
    parser.add_argument("--no-registers", action="store_true", help="test the build without sign-in or cash registers")
    arguments = parser.parse_args()
    run(arguments.url, arguments.backend, arguments.no_login, arguments.no_registers)