# Playwright for Python - cheatsheet for verification scripts

Sync API. `from playwright.sync_api import sync_playwright, expect`

## Locators, in order of preference

```python
page.get_by_role("button", name="Save")          # role + accessible name
page.get_by_role("heading", name="Settings", level=2)
page.get_by_label("Email")                        # form fields via <label>
page.get_by_placeholder("Search")
page.get_by_text("No results")                    # substring by default
page.get_by_text("No results", exact=True)
page.get_by_alt_text("Company logo")
page.get_by_title("Close")
page.get_by_test_id("cart-count")                 # data-testid
page.locator("css=.legacy-widget")                # last resort
```

Narrowing:

```python
row = page.get_by_role("row").filter(has_text="Invoice #42")
row.get_by_role("button", name="Delete").click()
page.get_by_role("listitem").nth(2)
page.get_by_role("dialog").get_by_role("button", name="Confirm")
```

## Assertions (auto-retrying)

```python
expect(locator).to_be_visible()
expect(locator).to_be_hidden()
expect(locator).to_have_text("Saved")             # exact; regex allowed
expect(locator).to_contain_text("Saved")
expect(locator).to_have_count(3)
expect(locator).to_have_value("42")
expect(locator).to_be_enabled() / to_be_disabled() / to_be_checked()
expect(locator).to_have_attribute("aria-expanded", "true")
expect(page).to_have_url(re.compile(r"/orders/\d+$"))
expect(page).to_have_title("Checkout")
expect(locator).to_be_visible(timeout=15_000)     # per-call timeout in ms
```

Avoid `assert locator.is_visible()`: it checks once and does not retry.

## Waiting for real conditions

```python
page.wait_for_url("**/dashboard")
with page.expect_response(lambda r: "/api/orders" in r.url and r.status == 200) as resp:
    page.get_by_role("button", name="Place order").click()
print(resp.value.json())
page.wait_for_function("window.__appReady === true")
locator.wait_for(state="detached")
```

## Network

```python
page.on("request", lambda r: print(">>", r.method, r.url))
page.on("response", lambda r: print("<<", r.status, r.url))
page.on("requestfailed", lambda r: print("FAILED", r.url, r.failure))

# stub an endpoint for a deterministic check
page.route("**/api/flags", lambda route: route.fulfill(json={"newCheckout": True}))
```

## Forms, keyboard, files

```python
page.get_by_label("Country").select_option("India")
page.get_by_label("Accept terms").check()
page.get_by_label("Avatar").set_input_files("fixtures/avatar.png")
page.keyboard.press("Escape")
page.get_by_role("textbox").press("Control+A")
```

## Dialogs, popups, new tabs

```python
page.on("dialog", lambda d: d.accept())
with page.expect_popup() as pop:
    page.get_by_role("link", name="Open preview").click()
preview = pop.value
preview.wait_for_load_state()
```

## Viewports and devices

```python
iphone = p.devices["iPhone 13"]
context = browser.new_context(**iphone)
page = context.new_page()
```

## Logged-in checks

```python
context = browser.new_context()
page = context.new_page()
page.goto("http://localhost:3000/login")
page.get_by_label("Email").fill("test@example.test")
page.get_by_label("Password").fill("test-password")      # local test account only
page.get_by_role("button", name="Sign in").click()
page.wait_for_url("**/dashboard")
context.storage_state(path="auth.json")                 # reuse later:
context2 = browser.new_context(storage_state="auth.json")
```

Never type real user credentials into a script. Use a seeded local test account.

## Debugging a failing check

```bash
PWDEBUG=1 python3 check.py               # inspector, step through
```

```python
context.tracing.start(screenshots=True, snapshots=True, sources=True)
# ... steps ...
context.tracing.stop(path="trace.zip")   # open: python -m playwright show-trace trace.zip
```

## Static HTML

```python
page.goto("file:///abs/path/to/index.html")
```
