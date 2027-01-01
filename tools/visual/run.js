// Goes through the user scenarios of the preview and of the mind map as a user would (clicks,
// keys, typing), checks what is on the screen after each step and keeps a screenshot of it.
// The pages are the real ones (web/), driven by the plugin's real code (examples/bridge.rs)
// on the sample project in tools/visual/shop. Only the IDE around them is stood in for.
//
//   cargo build --example bridge && node tools/visual/run.js
//
// Writes docs/evidence/*.png and docs/evidence/README.md; exits with 1 when a check fails.
const { chromium, openPage, ROOT, fs, path } = require("./lib.js");

const OUT = path.join(ROOT, "docs/evidence");
const SHOP = path.join(ROOT, "tools/visual/shop");
const report = [];
let failed = 0;
let section = null;

const scenario = (id, title, want) => {
  section = { id, title, want, steps: [] };
  report.push(section);
  console.log(`\n${id} ${title}`);
};
/** One step: what the user does, what must be true after it, and a screenshot. */
const step = async (view, does, checks, shot) => {
  const results = [];
  for (const [what, ok, got] of checks) {
    results.push({ what, ok: Boolean(ok), got });
    if (!ok) failed += 1;
    console.log(`  ${ok ? "✓" : "✗"} ${what}${ok ? "" : ` — got: ${got}`}`);
  }
  let image = null;
  if (shot && view) {
    image = `${section.id}-${section.steps.length + 1}-${shot}.png`;
    await view.page.screenshot({ path: path.join(OUT, image) });
  }
  section.steps.push({ does, results, image });
};

const text = (view, selector) => view.page.locator(selector).first().innerText();
const stepsText = async (view) => (await view.page.locator(".step .text").allInnerTexts()).join(" | ");
// What the plugin asked the IDE to do after the latest click. The reply travels page →
// plugin → page, so this waits for an effect newer than the one read before.
const last = async (view) => {
  const seen = view.seen ?? 0;
  for (let waited = 0; view.effects.length <= seen && waited < 3000; waited += 25) await new Promise((r) => setTimeout(r, 25));
  view.seen = view.effects.length;
  return JSON.stringify(view.effects[view.effects.length - 1] ?? null);
};

async function preview(browser) {
  let v = await openPage(browser, { view: "preview", project: SHOP, editor: "specs/orders/checkout.spec", width: 640, height: 820 });
  const page = v.page;
  await page.waitForSelector(".scenario");

  scenario("P1", "Mở spec data-driven và đọc step với dữ liệu thật", "Mở file là thấy ngay step đã điền giá trị của dòng 1, không phải làm gì thêm.");
  let all = await stepsText(v);
  await step(v, "Mở `specs/orders/checkout.spec` (bảng `table: customers.csv`, 12 dòng).", [
    ["Thanh dòng hiện 'Row 1 / 12' và tóm tắt dòng", (await text(v, ".rowbar")).includes("12") && (await text(v, ".rowbar .summary")).includes("An Nguyen"), await text(v, ".rowbar")],
    ["Context step đã điền email của dòng 1", all.includes("Đăng nhập với email an@example.com"), all.slice(0, 120)],
    ["Step trong scenario đã điền hạng và tên của dòng 1", all.includes("Kiểm tra hạng gold của khách An Nguyen"), all],
    ["Thanh dòng chỉ một dòng; nguồn và kích thước bảng (12 dòng × 5 cột) nằm trong chú thích của dòng đang chọn", (await page.locator(".rowbar .record").getAttribute("title")).startsWith("table: customers.csv · 12 rows × 5 columns\n") && (await page.locator(".rowbar").evaluate((el) => el.getBoundingClientRect().height)) <= 40, `${await page.locator(".rowbar .record").getAttribute("title")} / ${await page.locator(".rowbar").evaluate((el) => el.getBoundingClientRect().height)}`],
    ["Chỉ hiện dòng đang chọn (bản ghi); bảng đầy đủ không hiện cùng lúc", (await page.locator(".rowbar .record").count()) === 1 && (await page.locator("table.pick").count()) === 0, `record ${await page.locator(".rowbar .record").count()}, table ${await page.locator("table.pick").count()}`],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "mo-spec");

  scenario("P2", "Chuyển qua lại giữa các dòng dữ liệu", "Đổi dòng bằng một thao tác; giá trị trong mọi step đổi theo; vẫn biết đang ở dòng nào khi đã cuộn xuống.");
  await page.click('.rowbar button[title^="Next row"]');
  await page.click('.rowbar button[title^="Next row"]');
  all = await stepsText(v);
  await step(v, "Bấm ▶ (dòng sau) hai lần.", [
    ["Đang ở dòng 3", (await page.inputValue(".rowbar .nav input")) === "3", await page.inputValue(".rowbar .nav input")],
    ["Step dùng dữ liệu dòng 3 (Chi Lê, member, Huế)", all.includes("chi@example.com") && all.includes("Kiểm tra hạng member của khách Chi Lê") && all.includes("Phí giao tới Huế"), all],
    ["Bản ghi trên thanh dòng là dòng 3 (Chi Lê)", (await text(v, ".rowbar .summary")).includes("Chi Lê"), await text(v, ".rowbar .summary")],
  ], "dong-3");
  await page.locator(".scenario").nth(2).scrollIntoViewIfNeeded();
  await page.keyboard.press("ArrowRight");
  all = await stepsText(v);
  await step(v, "Cuộn xuống scenario cuối rồi nhấn phím →.", [
    ["Thanh dòng vẫn nằm trong khung nhìn sau khi cuộn", await page.locator(".rowbar").isVisible() && (await page.locator(".rowbar").boundingBox()).y < 80, JSON.stringify(await page.locator(".rowbar").boundingBox())],
    ["Chuyển sang dòng 4 (Dũng Phạm) mà không phải cuộn lên", (await text(v, ".rowbar .summary")).includes("Dũng Phạm") && all.includes("Đăng xuất Dũng Phạm"), await text(v, ".rowbar .summary")],
    ["Vị trí cuộn được giữ nguyên (scenario cuối vẫn trong khung)", await page.locator(".scenario").nth(2).isVisible(), ""],
  ], "phim-mui-ten");
  await page.locator(".scroll").evaluate((el) => el.scrollTo(0, 0));
  await page.click(".rowbar .btn.toggle");
  const tableOnly = (await page.locator(".rowbar table.pick").count()) === 1 && (await page.locator(".record").count()) === 0;
  const marked = await text(v, "tr.sel");
  await page.locator("table.pick tbody tr").nth(6).click();
  const row7 = await text(v, "tr.sel");
  await page.fill(".rowbar .nav input", "12");
  await page.locator(".rowbar .nav input").press("Enter");
  all = await stepsText(v);
  await step(v, "Bấm **▸ All rows** để mở bảng, bấm vào dòng 7, rồi gõ 12 vào ô số dòng.", [
    ["Mở bảng thì bản ghi biến mất: chỉ còn bảng, dòng 4 đang chọn được tô", tableOnly && marked.includes("Dũng Phạm"), marked],
    ["Bấm dòng 7 → Khánh Bùi", row7.includes("Khánh Bùi"), row7],
    ["Gõ 12 → Quỳnh Mai (dòng cuối), nút ▶ bị khoá", (await text(v, "tr.sel")).includes("Quỳnh Mai") && (await page.locator('.rowbar button[title^="Next row"]').isDisabled()), await text(v, "tr.sel")],
    ["Dòng 12 tự cuộn vào khung của bảng", await page.locator("tr.sel").isVisible(), ""],
  ], "dong-12");

  // Five rows in view, and columns as wide as the user makes them.
  const inView = () => page.evaluate(() => {
    const wrap = document.querySelector(".rowbar .tablewrap");
    const box = wrap.getBoundingClientRect();
    const head = wrap.querySelector("thead th").getBoundingClientRect().bottom;
    return [...wrap.querySelectorAll("tbody tr")].filter((tr) => { const r = tr.getBoundingClientRect(); return r.top >= head - 1 && r.bottom <= box.bottom + 1; }).length;
  });
  const widthOf = (n) => page.evaluate((n) => Math.round(document.querySelectorAll(".rowbar thead th")[n].getBoundingClientRect().width), n);
  const cellOf = (n) => page.evaluate((n) => Math.round(document.querySelector(".rowbar tbody tr").children[n].getBoundingClientRect().width), n);
  const rowsInView = await inView();
  const drag = async (n, by) => {
    const g = await page.locator(".rowbar thead th").nth(n).locator(".grip").boundingBox();
    await page.mouse.move(g.x + g.width / 2, g.y + g.height / 2);
    await page.mouse.down();
    await page.mouse.move(g.x + g.width / 2 + by, g.y + g.height / 2, { steps: 6 });
    await page.mouse.up();
  };
  const w0 = await widthOf(1);
  await drag(1, 90);
  const wide = [await widthOf(1), await cellOf(1)];
  await drag(1, -(w0 + 90 - 50));
  const narrow = [await widthOf(1), await cellOf(1)];
  await page.locator(".rowbar table.pick tbody tr.sel").click();
  await page.keyboard.press("ArrowUp");
  const kept = await widthOf(1);
  await page.screenshot({ path: path.join(ROOT, "docs", "ux", "table-five-rows-resized.png") });
  await page.locator(".rowbar thead th").nth(1).locator(".grip").dblclick();
  const back = await widthOf(1);
  await step(v, "Bảng 12 dòng đang mở: kéo mép phải của tiêu đề cột đầu sang phải 90px, rồi kéo hẹp lại còn 50px; chọn dòng khác; bấm đúp vào mép.", [
    ["Khung bảng hiện đúng 5 dòng, các dòng còn lại cuộn trong bảng", rowsInView === 5, String(rowsInView)],
    ["Kéo sang phải: cột rộng thêm 90px, ô dữ liệu rộng theo", Math.abs(wide[0] - (w0 + 90)) <= 2 && wide[1] === wide[0], `${w0} → ${wide}`],
    ["Kéo sang trái: cột hẹp hơn cả nội dung (50px), chữ bị cắt bằng …", Math.abs(narrow[0] - 50) <= 2 && narrow[1] === narrow[0], String(narrow)],
    ["Chọn dòng khác (trang vẽ lại) thì cột vẫn giữ độ rộng", kept === narrow[0], String(kept)],
    ["Bấm đúp vào mép: cột về độ rộng theo nội dung", Math.abs(back - w0) <= 2, `${back} / ${w0}`],
  ]);

  scenario("P3", "Tìm một dòng theo giá trị", "Bảng dài: gõ vài chữ để còn lại các dòng cần xem, bấm vào là step đổi theo.");
  await page.fill(".rowbar .filter", "gold");
  const shown = await page.locator("table.pick tbody tr").count();
  await page.locator("table.pick tbody tr").nth(1).click();
  all = await stepsText(v);
  await step(v, "Gõ `gold` vào ô lọc, bấm kết quả thứ hai.", [
    ["Còn 4 dòng hạng gold", shown === 4, String(shown)],
    ["Chọn đúng dòng 4 của file (Dũng Phạm), không phải dòng 2", (await page.inputValue(".rowbar .nav input")) === "4" && all.includes("Dũng Phạm"), await page.inputValue(".rowbar .nav input")],
  ], "loc-dong");
  await page.fill(".rowbar .nav input", "5");
  await page.locator(".rowbar .nav input").press("Enter");
  all = await stepsText(v);
  await step(v, "Sang dòng 5 — dòng có ô `cart_total` trống.", [
    ["Giá trị trống được ghi rõ là 'empty', không biến mất", all.includes("trị giá empty cho Giang Võ"), all],
  ], "o-trong");

  scenario("P4", "Đối chiếu giá trị với tham số gốc", "Biết giá trị nào đến từ tham số / cột nào; quay về xem đúng như viết trong file.");
  await page.locator(".step .value").first().hover();
  const hot = await page.locator(".hot").count();
  await step(v, "Rê chuột lên một giá trị trong step.", [
    ["Cột nguồn được tô sáng (trong bảng và trên thanh dòng)", hot >= 2, String(hot)],
    ["Tooltip ghi tên tham số", (await page.locator(".step .value").first().getAttribute("title")) === "<email>", await page.locator(".step .value").first().getAttribute("title")],
  ], "cot-nguon");
  await page.click(".bar .btn.viewopts");
  await page.click('.seg button[data-show="names"]');
  all = await stepsText(v);
  await step(v, "Bấm **⚙** rồi **Name**.", [
    ["Step hiện lại tên tham số", all.includes("Đăng nhập với email <email>") && all.includes("Kiểm tra hạng <tier> của khách <name>"), all],
  ], "tham-so");
  await page.click('.seg button[data-show="both"]');
  await page.keyboard.press("Escape");

  scenario("P5", "Xem concept chạy những step nào với dữ liệu này", "Mở concept tại chỗ; step bên trong nhận đúng đối số và giá trị của dòng đang chọn.");
  await page.locator(".scenario").first().locator(".mark.fold").first().click();
  const nested = (await page.locator(".nested .step .text").allInnerTexts()).join(" | ");
  await step(v, "Bấm ▸ ở step `Thanh toán giỏ hàng trị giá …` (dòng 5: Giang Võ, Cần Thơ).", [
    ["Step con nhận đối số của step gọi: tổng tiền rỗng, Cần Thơ, Giang Võ", nested.includes("Chọn địa chỉ giao hàng ở Cần Thơ") && nested.includes("Trừ tiền trong ví của Giang Võ"), nested],
    ["Step con chưa có implementation được đánh dấu", (await page.locator(".nested .badge.warn").count()) === 1, String(await page.locator(".nested .badge.warn").count())],
  ], "concept");

  scenario("P6", "Xem dữ liệu của `<table:…>` và `<file:…>`, bảng trong step", "Không rời spec vẫn đọc được bảng CSV và nội dung file mà step nhận.");
  await page.locator(".scenario").nth(1).scrollIntoViewIfNeeded();
  const under = (await page.locator(".scenario").nth(1).locator(".under").allInnerTexts()).join(" | ");
  await step(v, "Cuộn tới scenario `Tính phí giao hàng` — không bấm gì.", [
    ["Bảng phí hiện 4 dòng × 3 cột, có dữ liệu", under.includes("4 rows × 3 columns") && under.includes("Đà Nẵng") && under.includes("25000"), under.slice(0, 200)],
    ["Nội dung file text hiện ngay dưới step", under.includes("Hoá đơn điện tử sẽ được gửi qua email") && under.includes("3 lines"), under.slice(-200)],
  ], "table-file");
  await page.locator(".scenario").nth(1).locator(".special").first().click();
  const folded = (await page.locator(".scenario").nth(1).locator(".under").allInnerTexts()).join(" | ");
  await step(v, "Bấm vào `<table:shipping_fees.csv>` để gập lại.", [
    ["Bảng phí được gập, nội dung file text vẫn hiện", !folded.includes("25000") && folded.includes("Hoá đơn điện tử"), folded.slice(0, 200)],
  ], "gap-lai");
  await page.locator(".scenario").first().scrollIntoViewIfNeeded();
  const inline = await page.locator(".scenario").first().locator(".under table").first().innerText();
  const cellFile = await page.locator(".scenario").first().locator(".under").innerText();
  await step(v, "Xem bảng viết kèm step `Hoá đơn hiển thị các dòng`.", [
    ["Ô `<name>`, `<city>`, `<tier>` trong bảng cũng được điền theo dòng đang chọn", inline.includes("Giang Võ") && inline.includes("Cần Thơ") && inline.includes("member") && inline.includes("website"), inline],
    ["Ô `<file:invoice_note.txt>` trong bảng hiện nội dung file ngay dưới bảng", inline.includes("<file:invoice_note.txt>") && cellFile.includes("Cảm ơn quý khách đã mua hàng"), cellFile.slice(-200)],
  ], "bang-trong-step");

  scenario("P7", "Phát hiện chỗ sai trước khi chạy", "Tham số không khớp cột nào và step chưa cài đặt phải nổi bật ngay trong preview.");
  await page.locator(".scenario").nth(2).scrollIntoViewIfNeeded();
  const bad = await page.locator(".scenario").nth(2).innerText();
  await step(v, "Xem scenario `Gửi email xác nhận` (dùng `<voucher>` không có trong CSV).", [
    ["Có nhãn 'no column <voucher>'", bad.includes("no column <voucher>"), bad],
    ["Tham số vẫn hiện nguyên tên, không bị điền bừa", bad.includes("Nội dung email chứa <voucher>"), bad],
    ["Step chưa có implementation được đánh dấu", bad.includes("not implemented"), bad],
  ], "sai-cot");

  scenario("P8", "Chạy đúng thứ đang xem, nhảy tới mã nguồn", "Chạy với đúng dòng dữ liệu đang chọn; bấm là tới dòng tương ứng trong file.");
  await page.click(".rowbar .btn.run");
  const runRow = await last(v);
  await page.locator(".scenario").nth(1).locator(".schead .btn.run").click();
  const runScenario = await last(v);
  const runButtons = await page.evaluate(() => [...document.querySelectorAll(".rowbar .btn.run")].map((b) => b.innerText.trim()));
  await page.click(".bar .btn.viewopts");
  const said = await page.evaluate(() => ({
    spec: document.querySelector(".bar .btn.run")?.innerText.replace(/\s+/g, " ").trim(),
    row: document.querySelector(".rowbar .btn.run")?.innerText.replace(/\s+/g, " ").trim(),
    scenario: document.querySelector(".schead .btn.run")?.innerText.trim(),
    label: document.querySelector(".bar .seglabel")?.innerText.trim(),
    show: [...document.querySelectorAll(".bar .seg:not(.mode) button")].map((b) => b.innerText.trim()),
    concepts: document.querySelector(".bar label.check input[type=checkbox]") ? document.querySelector(".bar label.check").innerText.trim() : null,
  }));
  await page.keyboard.press("Escape");
  const menuShut = (await page.locator(".viewmenu").count()) === 0;
  await page.locator(".bar .btn.run").first().click();
  const runSpec = await last(v);
  await step(v, "Bấm **▶ Chạy dòng 5**, ▶ của scenario `Tính phí giao hàng`, rồi ▶ ở thanh trên cùng.", [
    ["Cạnh dòng dữ liệu chỉ có một nút chạy: dòng đang chọn (không còn nút All)", runButtons.length === 1 && /5$/.test(runButtons[0]), JSON.stringify(runButtons)],
    ["Ba nút chạy nói bằng chữ nó chạy gì (trước đây là ba tam giác ▶ giống nhau)", said.spec === "▶ Run all rows" && said.row === "▶ Run row 5" && said.scenario === "▶ Run", JSON.stringify(said)],
    ["Ba nút chọn cách hiện tham số có nhãn đứng trước và tên nói rõ (trước đây: Both / Values / Parameters, không nhãn)", said.label === "Parameters show" && said.show.join("|") === "Name + value|Value|Name", JSON.stringify(said)],
    ["Mở concept là một ô đánh dấu, không phải nút tam giác cạnh nút chạy", said.concepts === "Expand concepts", JSON.stringify(said)],
    ["Danh sách lựa chọn sau nút ⚙ đóng lại bằng Escape", menuShut, ""],
    ["▶ ở thanh trên cùng chạy cả spec với mọi dòng (không có --table-rows)", runSpec.includes("specs/orders/checkout.spec") && !runSpec.includes("--table-rows"), runSpec],
    ["Plugin gọi `gauge run --table-rows 5` cho spec", runRow.includes("gauge run --table-rows 5 specs/orders/checkout.spec"), runRow],
    ["Lần chạy cả spec dùng configuration riêng của file: tab Run tên “Gauge: checkout.spec”", runRow.includes('"tab":"Gauge: checkout.spec"'), runRow],
    ["Plugin chạy đúng scenario (dòng 24 của file) với dòng dữ liệu 5", runScenario.includes("--table-rows 5 specs/orders/checkout.spec:24"), runScenario],
  ]);
  await page.locator(".scenario").nth(1).locator("h2").click();
  const openScenario = await last(v);
  await page.locator(".scenario").first().locator(".badge.concept").first().click();
  const openConcept = await last(v);
  await page.locator(".scroll").evaluate((el) => el.scrollTo(0, 0));
  // (Where the rows come from is said with the table, when it is open.)
  const wasShut = (await page.locator(".rowbar .src").count()) === 0;
  if (wasShut) await page.locator(".rowbar .btn.toggle").click();
  await page.locator(".rowbar .src").first().click();
  const openCsv = await last(v);
  if (wasShut) await page.locator(".rowbar .btn.toggle").click();
  await page.locator("button.special", { hasText: "file:invoice_note.txt" }).first().click({ modifiers: ["Control"] });
  const openNote = await last(v);
  await step(v, "Giữ Ctrl bấm `<file:invoice_note.txt>`; bấm tên scenario, nhãn *concept*, rồi `table: customers.csv`.", [
    ["Mở spec tại dòng của scenario", openScenario.includes("specs/orders/checkout.spec:24"), openScenario],
    ["Mở file concept tại định nghĩa", openConcept.includes("specs/concepts/shop.cpt:1"), openConcept],
    ["Mở file CSV", openCsv.includes("data/customers.csv:1"), openCsv],
    ["Giữ Ctrl và bấm `<file:invoice_note.txt>` → mở đúng file đó để sửa", /invoice_note\.txt:1/.test(openNote), openNote],
  ]);

  scenario("P9", "Preview theo kịp khi đang sửa spec", "Sửa file bên trái, preview bên phải đổi theo mà vẫn giữ dòng đang chọn.");
  const source = fs.readFileSync(path.join(SHOP, "specs/orders/checkout.spec"), "utf8");
  await v.type(source.replace("* Đăng xuất <name>", "* Tạm biệt <name> ở <city>"));
  await page.waitForFunction(() => document.body.innerText.includes("Tạm biệt"));
  all = await stepsText(v);
  await step(v, "Sửa step tear down thành `* Tạm biệt <name> ở <city>` (chưa lưu).", [
    ["Preview hiện step mới, đã điền giá trị", all.includes("Tạm biệt Giang Võ ở Cần Thơ"), all.slice(-120)],
    ["Vẫn ở dòng 5", (await page.inputValue(".rowbar .nav input")) === "5", await page.inputValue(".rowbar .nav input")],
    ["Step mới chưa có implementation nên được đánh dấu", (await page.locator(".section").last().innerText()).includes("not implemented"), ""],
    ["Tear down là một khối riêng có khung, nằm ngoài khối của scenario cuối", await page.evaluate(() => { const td = document.querySelector(".frame.teardown"); const last = [...document.querySelectorAll(".scenario")].at(-1); return !!td && !td.closest(".scenario") && getComputedStyle(td).borderTopStyle === "dashed" && td.getBoundingClientRect().top >= last.getBoundingClientRect().bottom + 8 && td.querySelector(".fhead").innerText.toLowerCase().startsWith("tear down"); }), ""],
    ["Các step chạy trước mỗi scenario cũng là một khối riêng", await page.evaluate(() => { const b = document.querySelector(".frame.setup"); return !!b && !b.closest(".scenario") && b.querySelectorAll(".step").length > 0; }), ""],
  ], "dang-sua");
  await v.close();

  v = await openPage(browser, { view: "preview", project: SHOP, editor: "specs/orders/discount.spec", width: 640, height: 560, theme: "dark" });
  await v.page.waitForSelector(".scenario");
  scenario("P10", "Bảng dữ liệu riêng của scenario", "Scenario có bảng riêng thì chọn dòng ngay tại scenario đó, không ảnh hưởng scenario khác.");
  const first = v.page.locator(".scenario").first();
  const closedFirst = (await first.locator(".data .record").count()) === 1 && (await first.locator("table.pick").count()) === 0;
  await first.locator(".data .btn.toggle").click();
  const openFirst = (await first.locator(".data .record").count()) === 0 && (await first.locator("table.pick").count()) === 1;
  await first.locator("table.pick tbody tr").nth(2).click();
  all = await stepsText(v);
  await step(v, "Mở `discount.spec` (giao diện tối), bấm **▸ All rows** ở scenario đầu rồi bấm dòng 3 của bảng.", [
    ["Lúc mở chỉ thấy dòng đang chọn; mở bảng thì bản ghi nhường chỗ cho bảng", closedFirst && openFirst, `${closedFirst} ${openFirst}`],
    ["Step của scenario dùng dòng 3: VIP50, 5000000, 50", all.includes("Nhập mã VIP50") && all.includes("Đơn tối thiểu 5000000 được giảm 50 phần trăm"), all],
    ["Scenario không có bảng giữ nguyên giá trị tĩnh", all.includes('Nhập mã "TET2020"'), all],
    ["Không có thanh dòng của spec (spec không có bảng)", (await v.page.locator(".rowbar").count()) === 0, ""],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "bang-scenario");
  await v.close();

  // The pane the preview usually has: the tool window beside the code.
  v = await openPage(browser, { view: "preview-panel", project: SHOP, editor: "specs/orders/checkout.spec", width: 440, height: 760 });
  const p = v.page;
  await p.waitForSelector(".scenario");
  scenario("P11", "Đọc dòng dữ liệu trong khung hẹp (440px)", "Biết đang ở dòng nào, dòng đó có những giá trị gì (đủ mọi cột), và mỗi giá trị trong step đến từ cột nào — không cần rê chuột, không bị cắt.");
  for (let i = 0; i < 4; i++) await p.keyboard.press("ArrowRight");
  const pairs = await p.locator(".rowbar .record .pair").allInnerTexts();
  const fits = (sel) => p.locator(sel).evaluate((el) => el.scrollWidth <= el.clientWidth + 1);
  const chip = p.locator(".step .value[data-k='tier']").first();
  const sameColour = (await chip.evaluate((el) => getComputedStyle(el).borderBottomColor)) === (await p.locator(".rowbar .pair.c2 .k").evaluate((el) => getComputedStyle(el).color));
  await step(v, "Mở `checkout.spec` trong tool window, bấm → 4 lần tới dòng 5 (dòng có ô trống).", [
    ["Bản ghi của dòng hiện đủ 5 cột kèm giá trị", pairs.length === 5 && pairs[1].includes("giang@example.com"), pairs.join(" | ")],
    ["Ô trống `cart_total` được ghi rõ là 'empty'", pairs[4].includes("cart_total") && pairs[4].includes("empty"), pairs[4]],
    ["Giá trị trong step mang tên tham số (`tier`)", (await chip.getAttribute("data-k")) === "tier" && (await chip.innerText()) === "member", await chip.innerText()],
    ["Giá trị trong step cùng màu với cột của nó trong bản ghi", sameColour, ""],
    ["Thanh trên và thanh dòng không bị cắt", (await fits(".bar")) && (await fits(".rowbar")), ""],
    ["Nút đổi dòng là ‹ ›, không dùng ▶ (dễ nhầm với nút chạy)", (await p.locator(".rowbar .nav").innerText()).includes("›") && !(await p.locator(".rowbar .nav").innerText()).includes("▶"), await p.locator(".rowbar .nav").innerText()],
  ], "ban-ghi-day-du");
  await p.click(".rowbar .btn.toggle");
  const box = p.locator(".rowbar .tablebox").first();
  const hidden = await box.evaluate((el) => el.classList.contains("more-right"));
  await box.locator(".edge.right").click();
  await p.waitForTimeout(600);
  const lastShown = await box.locator("th").last().evaluate((th) => { const r = th.getBoundingClientRect(), w = th.closest(".tablewrap").getBoundingClientRect(); return r.right <= w.right + 1; });
  await step(v, "Bấm **▸ All rows**; bảng rộng hơn khung: bấm mép **›** bên phải bảng.", [
    ["Bảng thay cho bản ghi (không hiện cả hai)", (await p.locator(".record").count()) === 0, ""],
    ["Bảng báo còn cột bị khuất bên phải", hidden, ""],
    ["Sau khi bấm, cột cuối `cart_total` nằm trong khung", lastShown, ""],
    ["Cột số dòng vẫn đứng yên bên trái", await box.locator("td.idx").first().evaluate((td) => td.getBoundingClientRect().left - td.closest(".tablewrap").getBoundingClientRect().left < 2), ""],
  ], "cot-bi-khuat");
  scenario("P12", "Lọc rồi đi qua các dòng khớp", "Lọc xong thì mũi tên phải đi qua đúng các dòng còn lại; nếu dòng đang xem không khớp bộ lọc thì phải được báo.");
  await p.fill(".rowbar .filter", "gold");
  await p.waitForSelector(".nav .filtered");
  const note = await text(v, ".more.outside");
  await step(v, "Đang ở dòng 5 (member), gõ `gold` vào ô lọc.", [
    ["Cạnh mũi tên ghi 'filter: 4'", (await text(v, ".nav .filtered")).includes("4"), await text(v, ".nav .filtered")],
    ["Báo dòng 5 không khớp bộ lọc, kèm đường tới dòng khớp đầu tiên", note.includes("5") && note.includes("Go to row 1"), note],
    ["Ô lọc vẫn giữ con trỏ để gõ tiếp", await p.evaluate(() => document.activeElement?.classList.contains("filter")), ""],
  ], "loc-khong-khop");
  await p.click('.rowbar button[title^="Next row"]');
  const at7 = await p.inputValue(".rowbar .nav input");
  await p.click('.rowbar button[title^="Previous row"]');
  const at4 = await p.inputValue(".rowbar .nav input");
  await step(v, "Bấm ›, rồi ‹.", [
    ["› từ dòng 5 tới dòng 7 (dòng gold kế tiếp), không phải dòng 6", at7 === "7", at7],
    ["‹ từ dòng 7 về dòng 4 (dòng gold trước đó)", at4 === "4", at4],
    ["Step dùng dữ liệu dòng 4", (await stepsText(v)).includes("Dũng Phạm"), ""],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "di-qua-dong-khop");
  await v.close();
}

/** The preview beside the code: narrow, after a run, and going with the caret. */
async function beside(browser) {
  const v = await openPage(browser, { view: "preview-panel", project: SHOP, editor: "specs/orders/discount.spec", width: 300, height: 420 });
  const p = v.page;
  await p.waitForSelector(".scenario");
  const shown = (selector) => p.locator(selector).first().isVisible();
  const box = (selector) => p.locator(selector).first().boundingBox();

  scenario("P30", "Preview trong khung hẹp cạnh code", "Người viết spec để preview cạnh code, khung chỉ rộng khoảng 300 px. Phần điều khiển phải gọn để nội dung spec hiện ra ngay; lựa chọn ít dùng nằm sau một nút.");
  const [title, view, run] = [await box(".bar .title"), await box(".bar .btn.run.spec"), await box(".bar .btn.viewopts")];
  const barHeight = (await box(".bar")).height;
  const firstText = await box(".scenario .step .text");
  const firstLine = await box(".scenario .step .line");
  await step(v, "Mở `discount.spec` với preview rộng 300 px.", [
    ["Tên file, nút View và nút chạy nằm trên một dòng", Math.abs(title.y - view.y) < 12 && Math.abs(view.y - run.y) < 12, JSON.stringify([title.y, view.y, run.y])],
    ["Thanh trên cùng chỉ cao một dòng (trước: ba dòng)", barHeight <= 36, String(barHeight)],
    ["Hai lựa chọn cách hiện step không chiếm chỗ: nằm sau nút ⚙", (await p.locator(".showgroup").count()) === 0 && (await p.locator(".check.concepts").count()) === 0, ""],
    ["Chữ của step dùng gần hết bề rộng dòng (trước: mất một phần cho '→ impl :12' vô hình)", firstText.width > firstLine.width - 40, `${firstText.width} / ${firstLine.width}`],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "hep-gon");
  await p.click(".bar .btn.viewopts");
  const seg = await box(".showgroup .seg");
  await step(v, "Bấm **⚙**.", [
    ["Hiện 'Parameters show' với ba nút và ô 'Expand concepts'", (await shown(".showgroup")) && (await shown(".check.concepts")), ""],
    ["Ba nút nằm trọn trong khung, không bị cắt (trước: nút 'Name' bị cắt)", seg.x >= 0 && seg.x + seg.width <= 300, JSON.stringify(seg)],
    ["Danh sách mở đè lên trang, không đẩy nội dung xuống", (await box(".bar")).height === barHeight, `${(await box(".bar")).height} / ${barHeight}`],
  ], "hep-view");
  await p.click('.showgroup button[data-show="values"]');
  await p.click(".bar .btn.viewopts");
  await step(v, "Chọn **Value**, rồi bấm **⚙** lần nữa.", [
    ["Lựa chọn được giữ, danh sách đóng lại", (await p.locator(".showgroup").count()) === 0 && (await p.locator(".scroll.show-values").count()) === 1, ""],
  ], "hep-view-gap");
  await p.locator(".scenario .step .line").first().hover();
  await step(v, "Rê chuột lên một step.", [
    ["Đường tới dòng code của step hiện ra phía trên cuối dòng", await shown(".scenario .step .ats"), ""],
  ], "hep-step-link");

  scenario("P31", "Kết quả lần chạy hiện ngay trong preview", "Bấm Run trong preview rồi phải nhìn sang cửa sổ Run mới biết kết quả. Người dùng muốn thấy scenario nào đạt, scenario nào hỏng và vì sao ngay tại chỗ đang đọc.");
  await step(v, "Chưa chạy lần nào.", [
    ["Không scenario nào ghi kết quả", (await p.locator(".outcome").count()) === 0 && (await p.locator(".lastrun").count()) === 0, ""],
  ], "ket-qua-chua-chay");
  await v.ran("# Mã giảm giá\n  ## Mã giảm theo phần trăm\n      * Nhập mã \"SALE10\"\n      * Đơn tối thiểu \"200000\" được giảm \"10\" phần trăm\n  ## Mã hết hạn bị từ chối\n");
  await p.waitForSelector(".outcome.running");
  await step(v, "Một lần chạy đang diễn ra: scenario đầu đã xong, scenario thứ hai đang chạy.", [
    ["Scenario đầu ghi '✓ Passed'", (await p.locator(".scenario").nth(0).locator(".outcome.passed").count()) === 1, await p.locator(".scenario").nth(0).locator(".schead").innerText()],
    ["Scenario thứ hai ghi 'Running…'", (await p.locator(".scenario").nth(1).locator(".outcome.running").count()) === 1, ""],
    ["Đầu trang ghi 'Running…'", (await text(v, ".lastrun")).includes("Running"), await text(v, ".lastrun")],
  ], "ket-qua-dang-chay");
  await v.ran("      * Nhập mã \"TET2020\"\n        \n        Failed Step: Nhập mã \"TET2020\"\n        Specification: specs/orders/discount.spec:19\n        Error Message: java.lang.AssertionError: expected the code to be refused\n        Stacktrace: \n        shop.Steps.enter(Steps.java:31)\n        java.base/java.lang.reflect.Method.invoke(Method.java:580)\n        com.thoughtworks.gauge.execution.MethodExecutor.execute(MethodExecutor.java:32)\n\nSpecifications:\t1 executed\t0 passed\t1 failed\t0 skipped\n");
  await p.waitForSelector(".outcome.failed");
  const failure = await text(v, ".scenario.failed .failure");
  await p.locator(".scenario.failed").scrollIntoViewIfNeeded();
  await step(v, "Lần chạy kết thúc: scenario thứ hai hỏng.", [
    ["Scenario thứ hai ghi '✕ Failed', khung viền đỏ", (await p.locator(".scenario").nth(1).locator(".outcome.failed").count()) === 1 && (await p.locator(".scenario.failed").count()) === 1, ""],
    ["Ngay dưới tên scenario là điều Gauge báo: step hỏng và thông báo lỗi", failure.includes("TET2020") && failure.includes("expected the code to be refused"), failure],
    ["Chỉ ba dòng đầu được hiện, kèm nút xem hết", (await p.locator(".failure pre").innerText()).split("\n").length <= 3 && (await text(v, ".failure .more")).includes("Show all"), await text(v, ".failure .more")],
    ["Đầu trang tóm tắt: 'Last run: 1 failed, 1 passed'", (await text(v, ".lastrun")) === "Last run: 1 failed, 1 passed", await text(v, ".lastrun")],
    ["Scenario đầu vẫn ghi '✓ Passed'", (await p.locator(".scenario").nth(0).locator(".outcome.passed").count()) === 1, ""],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "ket-qua-hong");
  await p.click(".failure .more");
  await step(v, "Bấm **Show all … lines**.", [
    ["Cả stack trace hiện ra", (await text(v, ".failure pre")).includes("MethodExecutor"), ""],
  ], "ket-qua-xem-het");

  scenario("P32", "Preview đi theo con trỏ trong code", "Spec dài, người dùng đang sửa scenario ở cuối file. Preview cạnh code phải hiện đúng scenario đó, không bắt người dùng tự cuộn.");
  await p.locator(".scroll").evaluate((el) => (el.scrollTop = 0));
  const visible = (index) => p.locator(".scenario").nth(index).evaluate((el) => { const s = el.closest(".scroll").getBoundingClientRect(); const r = el.getBoundingClientRect(); return r.top >= s.top - 1 && r.top < s.bottom - 20; });
  const before = await visible(1);
  await v.caret(17);
  await p.waitForSelector(".scenario.current");
  await step(v, "Con trỏ trong code xuống dòng 18, thuộc scenario thứ hai.", [
    ["Trước đó scenario thứ hai nằm ngoài khung nhìn", before === false, String(before)],
    ["Scenario thứ hai được đánh dấu là scenario đang sửa", await p.locator(".scenario").nth(1).evaluate((el) => el.classList.contains("current")), ""],
    ["Preview tự cuộn tới scenario đó", await visible(1), ""],
  ], "theo-con-tro");
  await p.locator(".scroll").evaluate((el) => (el.scrollTop = 0));
  await v.caret(18);
  await step(v, "Người dùng tự cuộn preview lên đầu, rồi con trỏ sang dòng kế trong cùng scenario.", [
    ["Preview không giật về: chỗ người dùng cuộn tới được giữ", (await p.locator(".scroll").evaluate((el) => el.scrollTop)) === 0, ""],
  ], "theo-con-tro-khong-giat");
  await v.caret(5);
  await step(v, "Con trỏ lên dòng 6, thuộc scenario đầu.", [
    ["Scenario đầu được đánh dấu, scenario thứ hai thôi", (await p.locator(".scenario").nth(0).evaluate((el) => el.classList.contains("current"))) && !(await p.locator(".scenario").nth(1).evaluate((el) => el.classList.contains("current"))), ""],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "theo-con-tro-len");
  await v.close();
}

/** Data that is wide (many columns) or long (values of a sentence and more). */
async function wideData(browser) {
  const WIDE = path.join(ROOT, "tools/visual/wide");
  let v = await openPage(browser, { view: "preview-panel", project: WIDE, editor: "specs/wide.spec", width: 320, height: 700 });
  let p = v.page;
  await p.waitForSelector(".scenario");
  scenario("P33", "Bảng 12 cột, giá trị dài, trong khung hẹp", "File dữ liệu thật thường có hàng chục cột và giá trị dài cả câu (địa chỉ, thông báo). Người đọc cần: thấy step gọn, đọc được trọn một dòng dữ liệu, và bảng không bị một cột dài đẩy hết các cột khác ra ngoài.");
  const letters = await p.evaluate(() => Math.max(...[...document.querySelectorAll(".step .text")].map((e) => e.getBoundingClientRect().height)));
  const narrowest = await p.evaluate(() => Math.min(...[...document.querySelectorAll(".step .text")].map((e) => e.getBoundingClientRect().width)));
  const long = p.locator(".step .value.long").first();
  await step(v, "Mở `wide.spec` (bảng `orders_wide.csv`: 8 dòng × 12 cột) với preview rộng 320 px.", [
    ["Phần đầu trang vẫn hai dòng mỏng: dòng dữ liệu nằm trên một dòng, cắt ở mép", (await p.locator(".rowbar").evaluate((el) => el.getBoundingClientRect().height)) <= 70, String(await p.locator(".rowbar").evaluate((el) => el.getBoundingClientRect().height))],
    ["Chữ của step không bị nhãn ép thành mỗi dòng một chữ cái (trước: step có nhãn 'not implemented' cao hàng trăm px)", narrowest > 150 && letters < 160, `${narrowest} / ${letters}`],
    ["Giá trị dài trong step được cắt bằng …", (await long.innerText()).endsWith("…") && (await long.innerText()).length <= 40, await long.innerText()],
    ["Cả giá trị nằm trong chú thích của nó", (await long.getAttribute("title")).includes("Thành phố Hồ Chí Minh, Việt Nam"), await long.getAttribute("title")],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "rong-hep");
  await long.click();
  const whole = await p.locator(".step .value.long").first().innerText();
  await step(v, "Bấm vào giá trị bị cắt.", [
    ["Giá trị hiện trọn vẹn", whole.includes("Thành phố Hồ Chí Minh, Việt Nam") && !whole.endsWith("…"), whole],
  ], "rong-gia-tri-day-du");
  await p.locator(".step .value.long").first().click();
  await p.locator(".rowbar .record").click();
  const card = await p.evaluate(() => { const r = document.querySelector(".rowbar .record.card"); if (!r) return null; const ks = [...r.querySelectorAll(".k")]; const vs = [...r.querySelectorAll(".v")]; const lefts = new Set(ks.map((k) => Math.round(k.getBoundingClientRect().left))); return { names: ks.length, column: lefts.size, address: vs[4].innerText, inside: vs.every((e) => e.getBoundingClientRect().right <= innerWidth), scrolls: r.scrollHeight > r.clientHeight }; });
  await step(v, "Bấm vào dòng dữ liệu đang chọn.", [
    ["Dòng mở thành danh sách: 12 cột, mỗi cột một dòng, tên thẳng một cột", card && card.names === 12 && card.column === 1, JSON.stringify(card)],
    ["Giá trị dài xuống dòng, hiện trọn vẹn, không tràn khung", card && card.address.includes("Thành phố Hồ Chí Minh, Việt Nam") && card.inside, JSON.stringify(card)],
    ["Danh sách có chiều cao giới hạn và cuộn được: không che hết spec", card && card.scrolls && (await p.locator(".scroll").evaluate((el) => el.getBoundingClientRect().height)) > 200, ""],
  ], "rong-danh-sach");
  await p.keyboard.press("ArrowRight");
  await step(v, "Nhấn → sang dòng 2.", [
    ["Danh sách vẫn mở và hiện dòng 2", (await p.locator(".rowbar .record.card .v").nth(1).innerText()).includes("Khai 2"), await p.locator(".rowbar .record.card .v").nth(1).innerText()],
  ], "rong-danh-sach-dong-2");
  await p.locator(".rowbar .record").click();
  await step(v, "Bấm lần nữa.", [["Dòng dữ liệu thu về một dòng", (await p.locator(".rowbar .record.card").count()) === 0 && (await p.locator(".rowbar").evaluate((el) => el.getBoundingClientRect().height)) <= 70, ""]], "rong-thu-lai");
  await v.close();

  v = await openPage(browser, { view: "preview", project: WIDE, editor: "specs/wide.spec", width: 900, height: 620 });
  p = v.page;
  await p.waitForSelector(".scenario");
  await p.locator(".rowbar .btn.toggle").click();
  const cols = await p.evaluate(() => { const wrap = document.querySelector(".rowbar .tablewrap"); const edge = wrap.getBoundingClientRect().right; const ths = [...wrap.querySelectorAll("thead th:not(.idx)")]; const td = wrap.querySelector("tbody tr td:nth-child(6)"); return { seen: ths.filter((th) => th.getBoundingClientRect().right <= edge).length, widest: Math.max(...ths.map((th) => th.getBoundingClientRect().width)), cut: td.scrollWidth > td.clientWidth, title: td.getAttribute("title") }; });
  await step(v, "Mở cùng file trong một tab rộng 900 px, bấm **▸ All rows**.", [
    ["Thấy trọn ít nhất 5 cột đầu (trước: cột địa chỉ và cột thông báo chiếm gần hết bề rộng)", cols.seen >= 5, JSON.stringify(cols)],
    ["Không cột nào rộng quá 300 px; giá trị dài bị cắt bằng …", cols.widest <= 300 && cols.cut, JSON.stringify(cols)],
    ["Cả giá trị nằm trong chú thích của ô", cols.title.includes("Thành phố Hồ Chí Minh, Việt Nam"), cols.title],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "rong-bang");
  await v.close();
}

/** Code is the default; the preview is a mode the user switches to and back from. */
async function modes(browser) {
  scenario("C1", "Mở spec: mặc định là code", "Bấm vào file `.spec` thì vào editor code như mọi file khác; preview không tự chen vào.");
  const manifest = fs.readFileSync(path.join(ROOT, "plugin.toml"), "utf8");
  const block = (head, has) => manifest.split(/\n(?=\[\[)/).filter((b) => b.startsWith(head) && b.includes(has));
  const editorDecl = block("[[contributes.customEditors]]", 'id = "preview"')[0] ?? "";
  const toolbar = block("[[contributes.menus]]", 'menu = "editor.title"')[0] ?? "";
  const keymap = block("[[contributes.keymaps]]", 'command = "preview"')[0] ?? "";
  section.steps.push({ does: "*(Kiểm tra khai báo trong `plugin.toml` — phần này do OpenIDEA thực thi, harness không dựng được khung IDE nên không có ảnh.)*", results: [], image: null });
  await step(null, "Đọc khai báo custom editor và menu của plugin.", [
    ["Custom editor `preview` có `priority = \"option\"`: OpenIDEA không dùng nó khi mở file, file mở bằng text editor (code)", /priority = "option"/.test(editorDecl), editorDecl],
    ["Không còn khai báo nào `priority = \"default\"` giành file `.spec`", !/priority = "default"/.test(manifest), ""],
    ["Nút **Gauge: Preview Specification** nằm trên thanh tab của editor khi file là spec", /command = "preview"/.test(toolbar) && /editorLangId == gauge/.test(toolbar), toolbar],
    ["Có phím tắt Ctrl+Alt+P cho lệnh preview", /Ctrl\+Alt\+P/.test(keymap), keymap],
  ]);

  scenario("C2", "Từ code sang preview: preview nằm bên cạnh code", "Một thao tác (nút trên thanh editor / Ctrl+Alt+P) là thấy preview của đúng file đang sửa, code vẫn còn đó.");
  let v = await openPage(browser, { view: "preview-panel", project: SHOP, editor: "specs/orders/checkout.spec", width: 440, height: 760 });
  const page = v.page;
  await page.waitForSelector(".scenario");
  let all = await stepsText(v);
  await step(v, "Đang mở `checkout.spec` ở chế độ code, bấm nút Preview → tool window **Gauge Preview** (bên phải, rộng 440px) hiện ra.", [
    ["Preview hiện đúng spec đang được focus", (await text(v, ".bar .title")).includes("checkout.spec"), await text(v, ".bar .title")],
    ["Step đã điền dữ liệu dòng 1", all.includes("Đăng nhập với email an@example.com"), all.slice(0, 100)],
    ["Không có công tắc Code/Preview thừa (code đang nằm ngay bên cạnh)", (await page.locator(".seg.mode").count()) === 0, ""],
    ["Thanh công cụ không bị tràn ở bề rộng 440px", await page.locator(".bar").evaluate((el) => el.scrollWidth <= el.clientWidth), ""],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "preview-ben-canh-code");

  scenario("C3", "Preview đi theo file đang sửa", "Chuyển sang spec khác thì preview đổi theo; sang file Java thì preview giữ nguyên spec đang xem; gõ trong code thì preview cập nhật.");
  await v.focus("specs/account/login.spec");
  await page.waitForFunction(() => document.querySelector(".bar .title")?.innerText.includes("login.spec"));
  all = await stepsText(v);
  await step(v, "Chuyển tab editor sang `login.spec`.", [
    ["Preview chuyển sang `login.spec`", all.includes("Đăng nhập sai mật khẩu 3 lần") || all.includes('Đăng nhập sai mật khẩu "3" lần'), all],
  ], "theo-file-khac");
  await v.focus("src/test/java/shop/Steps.java");
  await page.waitForTimeout(700);
  await step(v, "Chuyển tab editor sang `Steps.java` (không phải spec).", [
    ["Preview giữ nguyên `login.spec`, không báo lỗi", (await text(v, ".bar .title")).includes("login.spec") && (await page.locator(".scenario").count()) === 3, await text(v, ".bar .title")],
  ]);
  await page.locator(".bar .title").click();
  const back = await last(v);
  await step(v, "Bấm tên file trên preview.", [
    ["Plugin mở lại `login.spec` trong editor code", back.includes("specs/account/login.spec:1"), back],
  ]);
  await v.focus("specs/account/login.spec");
  const login = fs.readFileSync(path.join(SHOP, "specs/account/login.spec"), "utf8");
  await v.typeInCode(login.replace('"3" lần', '"4" lần'));
  await page.waitForFunction(() => document.body.innerText.includes("4"));
  all = await stepsText(v);
  await step(v, "Sửa trong code: đổi `\"3\" lần` thành `\"4\" lần` (chưa lưu).", [
    ["Preview hiện giá trị mới", /sai mật khẩu "?4"? lần/.test(all), all],
  ], "go-trong-code");
  // The IDE sends a message for a view to that view in every window: what the plugin sends
  // with a change made in another window (another project) is not this window's.
  await page.evaluate(() => window.__fromPlugin(JSON.stringify({ op: "data", pushed: true, panel: true, window: "/another/project", error: "The specification of another window" })));
  await page.waitForTimeout(500);
  const kept = [await text(v, ".bar .title"), await page.locator("body").innerText()];
  await step(v, "Trong một cửa sổ IDE khác (dự án khác) có người gõ vào một spec: plugin gửi nội dung mới kèm thay đổi đó.", [
    ["Preview của cửa sổ này giữ nguyên `login.spec`", kept[0].includes("login.spec") && !kept[1].includes("another window") && /sai mật khẩu "?4"? lần/.test(await stepsText(v)), kept[1].slice(0, 200)],
  ]);
  await v.close();

  v = await openPage(browser, { view: "preview-panel", project: SHOP, editor: "src/test/java/shop/Steps.java", width: 440, height: 300 });
  await v.page.waitForSelector(".empty");
  await step(v, "Mở tool window khi đang ở `Steps.java` và chưa xem spec nào.", [
    ["Preview hướng dẫn mở một file `.spec`, không báo lỗi", (await text(v, ".empty")).includes(".spec"), await text(v, ".empty")],
  ], "chua-co-spec");
  await v.close();

  scenario("C4", "Preview riêng một tab và quay lại code", "Muốn đọc preview toàn màn hình: Open With › Gauge Preview; một nút là về lại code.");
  v = await openPage(browser, { view: "preview", project: SHOP, editor: "specs/orders/checkout.spec", width: 900, height: 560 });
  await v.page.waitForSelector(".scenario");
  const seg = await text(v, ".seg.mode");
  await step(v, "Chuột phải file / tab → **Open With › Gauge Preview**: preview mở thành tab riêng.", [
    ["Thanh trên cùng có công tắc `Code | Preview`, Preview đang bật", seg.includes("Code") && (await text(v, ".seg.mode .on")).includes("Preview"), seg],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "preview-rieng-tab");
  await v.page.click(".seg.mode .code");
  const code = await last(v);
  await step(v, "Bấm **Code**.", [
    ["Plugin mở `checkout.spec` trong text editor (`open_editor_as_text`)", code.includes('"code":"specs/orders/checkout.spec"'), code],
  ]);
  await v.close();
}

/** A project of `count` specifications, to see how the map holds up. */
function bigProject(count, manyTags = 0) {
  const dir = fs.mkdtempSync(path.join(require("os").tmpdir(), "gauge-big-"));
  fs.mkdirSync(path.join(dir, "specs"));
  fs.writeFileSync(path.join(dir, "manifest.json"), '{"Language": "java"}');
  const areas = ["Đơn hàng", "Kho", "Khách hàng", "Báo cáo", "Thanh toán", "Vận chuyển"];
  const tags = ["smoke", "regression", "api", "ui", "slow", "payment"];
  for (let i = 0; i < count; i++) {
    let text = `# ${areas[i % areas.length]} ${i + 1}\ntags: ${tags[i % 3]}${manyTags ? `, nhóm-${(i % (manyTags - 6)) + 1}` : ""}\n\n`;
    for (let j = 0; j < (i % 5) + 2; j++) text += `## Trường hợp ${j + 1} của ${areas[i % areas.length].toLowerCase()} ${i + 1}\ntags: ${tags[3 + ((i + j) % 3)]}\n* Bước ${j}\n\n`;
    fs.writeFileSync(path.join(dir, "specs", `s${String(i).padStart(3, "0")}.spec`), text);
  }
  return dir;
}

async function mindmap(browser) {
  let v = await openPage(browser, { view: "mindmap", project: SHOP, width: 1400, height: 330 });
  const page = v.page;
  await page.waitForSelector(".node.spec");
  const scale = () => page.evaluate(() => Number(/scale\(([\d.]+)\)/.exec(document.querySelector("svg.map > g").getAttribute("transform"))[1]));

  scenario("M1", "Nhìn tổng quan dự án", "Mở tool window là đọc được theo một chiều trái → phải: dự án, rồi spec, rồi scenario, kèm tag.");
  await step(v, "Mở tool window **Gauge Mind Map** (khung dưới, 1400×330).", [
    ["6 specification và 15 scenario của dự án mẫu", (await text(v, ".counts")).includes("6 of 6") && (await text(v, ".counts")).includes("15 of 15"), await text(v, ".counts")],
    ["Đúng 2 cấp node: 6 node spec, 15 node scenario", (await page.locator(".node.spec").count()) === 6 && (await page.locator(".node.scenario").count()) === 15, ""],
    ["Một chiều trái → phải: mọi spec nằm bên phải dự án, mọi scenario nằm bên phải spec của nó", await page.evaluate(() => { const x = (el) => Number(/translate\(([-\d.]+)/.exec(el.getAttribute("transform"))[1]); const root = x(document.querySelector(".node.root")); const specs = [...document.querySelectorAll(".node.spec")].map(x); const scs = [...document.querySelectorAll(".node.scenario")].map(x); return specs.every((v) => v > root) && scs.every((v) => v > Math.max(...specs)); }), ""],
    ["Chữ ở cỡ đọc được (tỉ lệ ≥ 0.85), không bị thu nhỏ tới mức khó đọc", (await scale()) >= 0.85, String(await scale())],
    ["Có ghi chú nói bản đồ lớn hơn cửa sổ và cách xem hết", (await page.locator(".clipnote").isVisible()) && (await text(v, ".clipnote")).includes("press Fit to see all of it"), await text(v, ".clipnote")],
    ["Nút trên thanh công cụ đều có chữ: không còn nút chỉ có ký hiệu `#` hay `⟳`", await page.evaluate(() => { const said = [...document.querySelectorAll(".bar .btn")].map((b) => b.innerText.trim()); return said.includes("Tags") && said.includes("Reload") && !said.some((t) => t === "#" || t === "⟳"); }), await page.evaluate(() => [...document.querySelectorAll(".bar .btn")].map((b) => b.innerText.trim()).join(" | "))],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "tong-quan");
  await page.click('button[title^="Fit the map"]');
  await step(v, "Bấm **Fit**.", [
    ["Toàn bộ mindmap nằm trong khung", !(await page.locator(".clipnote").isVisible()), ""],
  ], "vua-khung");
  // A window the map fits in at 78 %: it opens whole. (It opened at 85 %, cut off at the
  // top and the bottom, with a note to press Fit.)
  {
    const whole = await scale();
    const shown = await page.evaluate(() => document.querySelector("svg.map").getBoundingClientRect().height);
    const tall = Math.round(330 - shown + 32 + ((shown - 32) / whole) * 0.78);
    const low = await openPage(browser, { view: "mindmap", project: SHOP, width: 1400, height: tall });
    await low.page.waitForSelector(".node.spec");
    const k = await low.page.evaluate(() => Number(/scale\(([\d.]+)\)/.exec(document.querySelector("svg.map > g").getAttribute("transform"))[1]));
    await step(low, `Mở mindmap trong khung 1400×${tall} (bản đồ vừa ở khoảng 78%).`, [
      ["Mở ra là thấy cả bản đồ, không phải bấm Fit: không có ghi chú “lớn hơn cửa sổ”", !(await low.page.locator(".clipnote").isVisible()), ""],
      ["Bản đồ tự thu nhỏ cho vừa, chữ vẫn đọc được (70% ≤ tỉ lệ < 85%)", k >= 0.7 && k < 0.85, String(k)],
    ], "mo-tron");
    await low.page.close();
  }

  scenario("M2", "Tìm scenario theo tên", "Gõ không dấu cũng ra; thấy ngay kết quả; Enter để đi tới, bấm đúp để mở.");
  await page.fill(".search", "hoan tien");
  const afterSearch = await text(v, ".counts");
  await page.locator(".search").press("Enter");
  const first = await text(v, ".detail");
  await page.locator(".search").press("Enter");
  const second = await text(v, ".detail");
  await step(v, "Gõ `hoan tien` (không dấu), nhấn Enter hai lần.", [
    ["Còn 1 spec 'Hoàn tiền' với 3 scenario", afterSearch.includes("1 of 6") && afterSearch.includes("3 of 15"), afterSearch],
    ["Phần khớp được tô đậm trong tên node", (await page.locator("tspan.hit").count()) >= 4, String(await page.locator("tspan.hit").count())],
    ["Enter chọn kết quả đầu, Enter lần nữa sang kết quả kế", first !== second && first.includes("Hoàn tiền") && second.includes("Hoàn tiền"), `${first} → ${second}`],
    ["Thanh chi tiết ghi file:dòng và tag của node đang chọn", /specs\/orders\/refund\.spec:\d+/.test(second), second],
  ], "tim-ten");
  await page.locator(".node.scenario", { hasText: "một phần" }).dblclick();
  const opened = await last(v);
  await step(v, "Bấm đúp scenario `Hoàn tiền một phần`.", [
    ["Mở refund.spec đúng dòng của scenario (dòng 8)", opened.includes("specs/orders/refund.spec:8"), opened],
  ]);

  scenario("M3", "Lọc theo tag", "Chọn tag là còn lại đúng các scenario mang tag đó (kể cả tag thừa hưởng từ spec); kết hợp nhiều tag.");
  await page.click(".tagbar .btn.clear");
  await page.locator(".tagbar .tag", { hasText: "smoke" }).click();
  const any = await text(v, ".counts");
  const names = (await page.locator(".node.scenario title").allTextContents()).join(" | ");
  await step(v, "Xoá lọc, bấm tag `smoke`.", [
    ["Còn 6 scenario: 3 của spec Đăng nhập (tag ở cấp spec) + 3 scenario gắn smoke", any.includes("6 of 15"), any],
    ["Scenario thừa hưởng tag từ spec có mặt", names.includes("Sai mật khẩu") && names.includes("Gửi email xác nhận"), names.slice(0, 200)],
  ], "tag-smoke");
  await page.locator(".tagbar .tag", { hasText: "payment" }).click();
  const anyTwo = await text(v, ".counts");
  await page.click(".tagbar .seg button:nth-child(2)");
  const allTwo = await text(v, ".counts");
  await step(v, "Bấm thêm tag `payment`, rồi chuyển **Any** → **All**.", [
    ["Bất kỳ: smoke hoặc payment → 9 scenario", anyTwo.includes("9 of 15"), anyTwo],
    ["Tất cả: smoke và payment → 1 scenario (Áp dụng ưu đãi…)", allTwo.includes("1 of 15") && (await page.locator(".node.scenario title").first().textContent()).includes("Áp dụng ưu đãi"), allTwo],
  ], "tag-tat-ca");
  await page.click(".tagbar .btn.run");
  const runTags = await last(v);
  await step(v, "Bấm **▶ Chạy theo tag đã chọn**.", [
    ["Plugin gọi `gauge run --tags \"smoke & payment\"`", runTags.includes("gauge run --tags smoke & payment"), runTags],
  ]);

  scenario("M4", "Chạy và thu gọn ngay trên mindmap", "Chạy một spec / scenario từ node; thu gọn nhánh không cần xem.");
  await page.click(".tagbar .btn.clear");
  await page.locator(".node.spec", { hasText: "Mã giảm giá" }).click();
  await page.click(".detail .btn.run");
  const runSpec = await last(v);
  await page.click('button[title^="Fit the map"]');
  await page.locator(".node.scenario", { hasText: "Sai mật khẩu" }).hover();
  await page.locator(".node.scenario", { hasText: "Sai mật khẩu" }).locator(".run").click();
  await page.waitForTimeout(150);
  const runScenario = await last(v);
  await step(v, "Chọn spec `Mã giảm giá` → **▶ Chạy**; rê lên scenario `Sai mật khẩu` → ▶.", [
    ["Chạy cả spec", runSpec.includes("gauge run specs/orders/discount.spec"), runSpec],
    ["Chạy đúng scenario theo dòng", runScenario.includes("gauge run specs/account/login.spec:7"), runScenario],
  ], "chay-node");
  const before = await page.locator(".node.scenario").count();
  await page.locator(".fold").first().click();
  const afterOne = await page.locator(".node.scenario").count();
  await page.locator(".bar .btn", { hasText: "Collapse all" }).click();
  await step(v, "Bấm nút tròn cạnh một spec, rồi **Thu hết**.", [
    ["Thu một spec: số node scenario giảm", afterOne < before, `${before} → ${afterOne}`],
    ["Thu hết: không còn node scenario, nút tròn ghi số scenario", (await page.locator(".node.scenario").count()) === 0 && /\d/.test(await page.locator(".fold text").first().textContent()), ""],
  ], "thu-gon");

  scenario("M6", "Xuất mindmap ra ảnh", "Cần đưa bản đồ spec vào tài liệu / slide / chat: lưu toàn bộ bản đồ đang hiển thị thành ảnh, không phải chụp màn hình từng phần.");
  await page.locator(".bar .btn", { hasText: "Expand all" }).click();
  await page.click('[data-act="export"]');
  await page.waitForSelector(".export.open .menu");
  const kinds = await page.locator(".export .menu button").allInnerTexts();
  await step(v, "Bấm **Export ▾** trên thanh công cụ.", [
    ["Có hai lựa chọn: PNG image, SVG image", kinds.join(",") === "PNG image,SVG image", kinds.join(",")],
  ], "export-menu");
  await page.click('[data-export="png"]');
  await page.waitForSelector(".exportnote:not([hidden])");
  const png = v.files["project-mindmap.png"];
  const size = png ? { w: png.readUInt32BE(16), h: png.readUInt32BE(20) } : {};
  const mapSize = await page.evaluate(() => { const b = document.querySelector("svg.map > g").getBBox(); return { w: b.width, h: b.height }; });
  if (png) fs.writeFileSync(path.join(OUT, "mindmap-export.png"), png);
  await step(v, "Chọn **PNG image** → hộp thoại lưu của IDE (ở đây: test nhận file, IDE thật mở hộp thoại Save).", [
    ["File đề xuất tên theo dự án: `project-mindmap.png`", !!png, Object.keys(v.files).join(",")],
    ["Là ảnh PNG thật", !!png && png.subarray(1, 4).toString() === "PNG", ""],
    ["Ảnh chứa toàn bộ bản đồ (lớn hơn khung nhìn 330px), nét gấp đôi màn hình", size.w >= mapSize.w * 2 && size.h >= mapSize.h * 2, `${size.w}×${size.h}px cho bản đồ ${Math.round(mapSize.w)}×${Math.round(mapSize.h)}`],
    ["Trang báo đã lưu ở đâu", (await text(v, ".exportnote")).includes("project-mindmap.png"), await text(v, ".exportnote")],
  ], "export-png");
  await page.click('[data-act="export"]');
  await page.click('[data-export="svg"]');
  await page.waitForFunction(() => document.querySelector(".exportnote")?.textContent.includes(".svg"));
  const svgFile = v.files["project-mindmap.svg"]?.toString("utf8") ?? "";
  const nodesShown = await page.locator(".node").count();
  if (svgFile) fs.writeFileSync(path.join(OUT, "mindmap-export.svg"), svgFile);
  await step(v, "**Export ▾ → SVG image**.", [
    ["File SVG độc lập: không còn class/CSS của trang, có nền", svgFile.startsWith("<?xml") && !svgFile.includes("class=") && svgFile.includes("<rect"), `${svgFile.length} ký tự`],
    ["Đủ mọi node đang hiển thị, có tên spec", (svgFile.match(/<g transform="translate\([-\d. ]+\)" fill/g) ?? []).length >= nodesShown && svgFile.includes("Mã giảm giá"), `${nodesShown} node`],
    ["Không kèm nút điều khiển (▶ chạy, nút thu gọn)", !svgFile.includes("<title>"), ""],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ]);
  await v.close();

  v = await openPage(browser, { view: "mindmap", project: SHOP, width: 1400, height: 560 });
  await v.page.waitForSelector(".node.spec");
  scenario("M7", "Đổi theme của mindmap", "Chọn màu cho bản đồ ngay trên thanh công cụ; lần mở sau vẫn giữ; ảnh xuất ra theo đúng theme.");
  {
    const p = v.page;
    const look = () => p.evaluate(() => ({
      look: document.querySelector(".stage").dataset.look,
      bg: getComputedStyle(document.querySelector(".stage")).backgroundColor,
      links: [...new Set([...document.querySelectorAll(".link.spec")].map((el) => getComputedStyle(el).stroke))].length,
      bar: getComputedStyle(document.querySelector(".bar")).backgroundColor,
    }));
    const ide = await look();
    await p.click('[data-act="look"]');
    await p.waitForSelector(".drop.look.open .menu");
    const names = await p.locator(".drop.look .menu button").allInnerTexts();
    await step(v, "Bấm **Theme ▾** trên thanh công cụ của mindmap.", [
      ["Có 5 theme, theme đang dùng (IDE theme) được đánh dấu ✓", names.length === 5 && names[0].includes("✓") && names[0].includes("IDE theme"), names.join(" | ")],
    ], "theme-menu");
    await p.click('[data-look="branches"]');
    const branches = await look();
    await step(v, "Chọn **Colour per specification**.", [
      ["Mỗi spec một màu nhánh riêng (6 spec → 6 màu đường nối)", branches.links === 6 && ide.links === 1, `${ide.links} → ${branches.links}`],
      ["Nền vẫn là nền của IDE", branches.bg === ide.bg, branches.bg],
    ], "theme-branches");
    await p.click('[data-act="look"]');
    await p.click('[data-look="paper"]');
    const paper = await look();
    await step(v, "Chọn **Paper**.", [["Nền bản đồ đổi sang màu giấy; thanh công cụ vẫn theo IDE", paper.bg !== ide.bg && paper.bar === ide.bar, `${ide.bg} → ${paper.bg}`]], "theme-paper");
    await p.click('[data-act="look"]');
    await p.click('[data-look="outline"]');
    await step(v, "Chọn **Outline** (đen trắng, để in).", [["Nền trắng", (await look()).bg === "rgb(255, 255, 255)", (await look()).bg]], "theme-outline");
    await p.click('[data-act="look"]');
    await p.click('[data-look="night"]');
    const night = await look();
    const told = await last(v);
    await p.click('[data-act="export"]');
    await p.click('[data-export="svg"]');
    await p.waitForFunction(() => document.querySelector(".exportnote")?.textContent.includes(".svg"));
    const nightSvg = v.files["project-mindmap.svg"]?.toString("utf8") ?? "";
    await p.click('[data-act="export"]');
    await p.click('[data-export="png"]');
    await p.waitForFunction(() => document.querySelector(".exportnote")?.textContent.includes(".png"));
    if (v.files["project-mindmap.png"]) fs.writeFileSync(path.join(OUT, "mindmap-export-night.png"), v.files["project-mindmap.png"]);
    await step(v, "Chọn **Night**, rồi **Export ▾ → SVG / PNG**.", [
      ["Nền bản đồ tối (IDE đang ở giao diện sáng)", night.bg === "rgb(15, 27, 45)", night.bg],
      ["Ảnh xuất ra có nền của theme Night", nightSvg.includes('fill="rgb(15, 27, 45)"'), nightSvg.slice(0, 300)],
      ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ") + told.slice(0, 0)],
    ], "theme-night");
    await p.reload();
    await p.waitForSelector(".node.spec");
    await step(v, "Đóng rồi mở lại tool window (tải lại trang).", [
      ["Theme Night được giữ lại (plugin lưu, trang không có bộ nhớ riêng)", (await look()).look === "night", (await look()).look],
    ], "theme-giu-lai");
  }
  await v.close();

  const big = bigProject(120);
  v = await openPage(browser, { view: "mindmap", project: big, width: 1400, height: 330, theme: "dark" });
  await v.page.waitForSelector(".node.spec");
  scenario("M5", "Dự án lớn (120 spec, 480 scenario)", "Vẫn mở được, vẫn tìm ra thứ cần tìm trong vài giây.");
  const counts = await text(v, ".counts");
  await step(v, "Mở mindmap của dự án 120 spec (giao diện tối).", [
    ["Đếm đủ 120 spec / 480 scenario", counts.includes("120 of 120") && counts.includes("480 of 480"), counts],
    ["Scenario được thu gọn sẵn để bản đồ không quá dày", (await v.page.locator(".node.scenario").count()) === 0, String(await v.page.locator(".node.scenario").count())],
  ], "du-an-lon");
  await v.page.fill(".search", "kho 8");
  await v.page.locator(".search").press("Enter");
  const found = await text(v, ".counts");
  await step(v, "Gõ `kho 8`, Enter.", [
    ["Còn vài spec khớp, scenario của chúng tự mở ra", /^\d of 120/.test(found) && (await v.page.locator(".node.scenario").count()) > 0, found],
    ["Chữ đọc được (tỉ lệ ≥ 0.85)", (await v.page.evaluate(() => Number(/scale\(([\d.]+)\)/.exec(document.querySelector("svg.map > g").getAttribute("transform"))[1]))) >= 0.85, ""],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "du-an-lon-tim");
  await v.close();
  fs.rmSync(big, { recursive: true, force: true });
}

/**
 * A project the size of a real regression suite: 1284 specifications in folders two deep,
 * with their names typed as macOS types them (accents as separate marks, Unicode NFD).
 */
function hugeProject() {
  const dir = fs.mkdtempSync(path.join(require("os").tmpdir(), "gauge-huge-"));
  fs.writeFileSync(path.join(dir, "manifest.json"), '{"Language": "java"}');
  const areas = { "thanh-toan": "Thanh toán", "chuyen-tien": "Chuyển tiền", "nap-tien": "Nạp tiền", "vi-tra-sau": "Ví trả sau", "uu-dai": "Ưu đãi", "tai-khoan": "Tài khoản" };
  const flows = ["pho-bien", "nguon-tien", "han-muc", "xac-thuc", "lich-su", "hoa-don", "loi-he-thong"];
  const names = ["Kiểm tra danh sách Phổ biến", "Thanh toán bằng nguồn tiền", "Chọn điểm đến", "Xác thực giao dịch", "Lịch sử giao dịch", "Hoá đơn điện nước", "Thông báo lỗi hệ thống"];
  let specs = 0;
  let scenarios = 0;
  const write = (folder, file, title, count) => {
    // Tags as a real suite has them: a kind, a team, and the id of the test case on every scenario.
    let text = `# ${title}\ntags: ${["smoke", "regression", "api"][specs % 3]}, team-${specs % 40}\n\n`;
    for (let j = 0; j < count; j++) text += `## ${title}: trường hợp ${j + 1}\ntags: ${["ui", "slow", "payment"][(specs + j) % 3]}, TC-${scenarios + j + 1}\n* Bước ${j}\n\n`;
    fs.mkdirSync(path.join(dir, "specs", folder), { recursive: true });
    fs.writeFileSync(path.join(dir, "specs", folder, file), text.normalize("NFD"));
    specs += 1;
    scenarios += count;
  };
  for (const [area, areaName] of Object.entries(areas)) {
    flows.forEach((flow, f) => {
      for (let i = 0; i < 24; i++) write(`${area}/${flow}`, `s${String(i).padStart(2, "0")}.spec`, `${names[f]} ${areaName} ${i + 1}`, 4 + ((i + f) % 4));
    });
  }
  // What nobody sorted into a flow yet: hundreds of files side by side in one folder.
  for (let i = 0; specs < 1284; i++) write("chua-phan-loai", `s${String(i).padStart(3, "0")}.spec`, `Chưa phân loại ${i + 1}`, 5 + (i % 3));
  return { dir, specs, scenarios };
}

async function large(browser) {
  const huge = hugeProject();
  const started = Date.now();
  let v = await openPage(browser, { view: "mindmap", project: huge.dir, width: 1400, height: 800 });
  const page = v.page;
  await page.waitForSelector(".node.folder", { timeout: 120000 });
  const took = Date.now() - started;
  const count = (selector) => page.locator(selector).count();
  const drawn = () => page.evaluate(() => document.querySelectorAll("svg.map *").length);
  const scale = () => page.evaluate(() => Number(/scale\(([\d.]+)\)/.exec(document.querySelector("svg.map > g").getAttribute("transform"))[1]));
  // Whether every node drawn with a name is inside or near the view, and whether a name has a separate accent mark.
  const marks = () => page.evaluate(() => [...document.querySelectorAll("svg.map text, .detail .name")].filter((el) => /[̀-ͯ]/.test(el.textContent)).length);
  const inView = (selector) => page.evaluate((sel) => {
    const el = document.querySelector(sel);
    if (!el) return false;
    const r = el.getBoundingClientRect();
    const view = document.querySelector("svg.map").getBoundingClientRect();
    return r.left >= view.left && r.right <= view.right && r.top >= view.top && r.bottom <= view.bottom;
  }, selector);
  const frame = () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));

  scenario("M8", `Dự án rất lớn (${huge.specs} spec, ${huge.scenarios} scenario, tên gõ kiểu macOS)`, "Mở ra là thấy dự án gồm những mảng nào, không phải một dải đường nối; đi từ mảng xuống spec bằng vài cú bấm; chữ tiếng Việt đúng dấu.");
  let counts = await text(v, ".counts");
  const folderNames = await page.locator(".node.folder text").allTextContents();
  const foldTexts = await page.locator(".fold text").allTextContents();
  const links = await count(".link");
  await step(v, `Mở mindmap của dự án ${huge.specs} spec (cửa sổ 1400×800).`, [
    [`Đếm đủ ${huge.specs} spec / ${huge.scenarios} scenario`, counts.includes(`${huge.specs} of ${huge.specs}`) && counts.includes(`${huge.scenarios} of ${huge.scenarios}`), counts],
    ["Dưới dự án là một cấp thư mục, tên theo đường dẫn `cha/con` (bỏ `specs/` chung), mỗi thư mục ghi số spec (24)", folderNames.length > 10 && folderNames.includes("thanh-toan/han-muc") && folderNames.every((n) => n.split("/").length <= 2) && foldTexts.includes("24"), `${folderNames.slice(0, 3).join(", ")} · ${foldTexts.slice(0, 3).join(" ")}`],
    ["43 thư mục → 43 đường nối từ dự án, không còn dải 1284 đường", links === 43, `${links} links`],
    ["Chữ đọc được (tỉ lệ ≥ 0.85)", (await scale()) >= 0.85, String(await scale())],
    ["Tên thư mục và dự án không có dấu rời", (await marks()) === 0, String(await marks())],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "mo");
  console.log(`  (first draw after ${took} ms, bridge included)`);

  const foldOf = (name) => page.locator(".node.folder", { hasText: name }).locator("xpath=following-sibling::*[1]");
  // To the folder, as a user would: the wheel.
  await page.mouse.move(700, 400);
  for (let i = 0; i < 60 && !(await page.locator(".node.folder", { hasText: "thanh-toan/pho-bien" }).count()); i++) await page.mouse.wheel(0, 200);
  await frame();
  await foldOf("thanh-toan/pho-bien").click();
  const specNames = await page.locator(".node.spec text").allTextContents();
  await step(v, "Cuộn tới thư mục `thanh-toan/pho-bien`, bấm nút số của nó.", [
    ["`thanh-toan/pho-bien` mở ra 24 spec, scenario còn gập (nút ghi số scenario)", specNames.length === 24 && (await count(".node.scenario")) === 0, String(specNames.length)],
    ["Tên spec là chữ tiếng Việt dựng sẵn: 'Kiểm tra danh sách Phổ biến…', không có dấu rời", specNames[0].startsWith("Kiểm tra danh sách Phổ biến") && (await marks()) === 0, specNames[0]],
    ["Thư mục vừa bấm đứng yên tại chỗ, vẫn trong khung nhìn", await page.locator(".node.folder", { hasText: "thanh-toan/pho-bien" }).evaluate((el) => { const r = el.getBoundingClientRect(); return r.top > 100 && r.bottom < 800 && r.left > 0; }), ""],
  ], "mo-thu-muc");

  await page.locator(".node.folder", { hasText: "thanh-toan/pho-bien" }).click();
  const folderDetail = await text(v, ".detail");
  await page.locator(".detail .btn.run").click();
  const ran = await last(v);
  await step(v, "Bấm vào thư mục `thanh-toan/pho-bien`, rồi **▶ Run** ở thanh chi tiết.", [
    ["Thanh chi tiết ghi đường dẫn thư mục và số spec", folderDetail.includes("specs/thanh-toan/pho-bien") && folderDetail.includes("24 specifications") && !folderDetail.includes("null"), folderDetail],
    ["Plugin chạy đúng thư mục đó", ran.includes("gauge run") && ran.includes("specs/thanh-toan/pho-bien") && !ran.includes(".spec"), ran],
  ], "chay-thu-muc");

  // It is above what was opened: scrolled to, as a user would.
  await page.mouse.move(700, 400);
  for (let i = 0; i < 40 && !(await page.locator(".node.folder", { hasText: "chua-phan-loai" }).count()); i++) await page.mouse.wheel(0, -300);
  await frame();
  await foldOf("chua-phan-loai").click();
  const parts = await page.locator(".node.folder", { hasText: "Specifications" }).allTextContents();
  await step(v, "Mở thư mục `chua-phan-loai` (276 spec nằm cạnh nhau trong một thư mục).", [
    ["Chia thành 3 phần theo thứ tự: 1–100, 101–200, 201–276", parts.length === 3 && parts[2].includes("201–276"), parts.join(" | ")],
  ], "thu-muc-phang");

  let t0 = Date.now();
  await page.click("text=Expand all");
  await frame();
  const expandMs = Date.now() - t0;
  const all = await page.evaluate(() => document.querySelectorAll("svg.map .node").length);
  const allDrawn = await drawn();
  await step(v, "Bấm **Expand all** (mở cả 1284 spec và mọi scenario).", [
    [`Trang chỉ vẽ phần quanh khung nhìn: dưới 400 node trên tổng ${huge.specs + huge.scenarios}`, all > 10 && all < 400, `${all} nodes, ${allDrawn} SVG elements`],
    ["Vẽ lại trong dưới 2 giây", expandMs < 2000, `${expandMs} ms`],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "mo-het");

  await page.mouse.move(700, 400);
  for (let i = 0; i < 12; i++) await page.mouse.wheel(0, 2400);
  await frame();
  const after = await page.evaluate(() => {
    const view = document.querySelector("svg.map").getBoundingClientRect();
    return [...document.querySelectorAll("svg.map .node.scenario")].filter((el) => {
      const r = el.getBoundingClientRect();
      return r.bottom > view.top && r.top < view.bottom && r.right > view.left && r.left < view.right;
    }).length;
  });
  await step(v, "Cuộn xuống 28 800 px bằng bánh xe chuột.", [
    ["Phần mới vào khung nhìn được vẽ ngay: có scenario trên màn hình", after > 5, String(after)],
    ["Số node đang vẽ vẫn nhỏ", (await count("svg.map .node")) < 400, String(await count("svg.map .node"))],
  ], "cuon");

  t0 = Date.now();
  await page.click("text=Fit");
  await frame();
  const fitMs = Date.now() - t0;
  const plain = await page.evaluate(() => ({ nodes: document.querySelectorAll("svg.map .node").length, texts: document.querySelectorAll("svg.map text").length }));
  await step(v, "Bấm **Fit** (cả bản đồ đã mở hết trong một khung nhìn).", [
    ["Thu nhỏ hết mức (5%): hàng nghìn node là những ô nhỏ, không vẽ chữ (quá nhỏ để đọc)", plain.nodes > 500 && plain.texts === 0, JSON.stringify(plain)],
    ["Bản đồ mở hết cao hơn khung nhìn kể cả ở 5%: trang nói rõ còn phần nằm ngoài", (await count(".stage.clipped")) === 1, ""],
    ["Vẽ trong dưới 3 giây", fitMs < 3000, `${fitMs} ms`],
  ], "fit-mo-het");

  await page.click("text=Collapse all");
  await page.fill(".search", "nguon tien vi tra sau 7");
  counts = await text(v, ".counts");
  const beforeEnter = await count(".node.spec");
  await page.locator(".search").press("Enter");
  await frame();
  const picked = await text(v, ".detail .name");
  await step(v, "Bấm **Collapse all**, gõ `nguon tien vi tra sau 7` (không dấu), Enter.", [
    ["Tìm không dấu ra tên gõ kiểu macOS: còn 1 spec", counts.startsWith("1 of"), counts],
    ["Ít kết quả: bỏ tầng thư mục, spec nối thẳng vào dự án", beforeEnter === 1 && (await count(".node.folder")) === 0, `${beforeEnter} spec`],
    ["Enter chọn spec đó, đưa vào giữa khung nhìn", picked.includes("Thanh toán bằng nguồn tiền Ví trả sau 7") && (await inView(".node.sel")), picked],
    ["Chữ đúng dấu ở node và thanh chi tiết", (await marks()) === 0, String(await marks())],
  ], "tim");

  await page.fill(".search", "thanh toan");
  counts = await text(v, ".counts");
  const closedFolders = await count(".node.folder");
  const shownSpecs = await count(".node.spec");
  await page.locator(".search").press("Enter");
  await frame();
  const first = await text(v, ".detail .name");
  await page.locator(".search").press("Enter");
  await frame();
  const second = await text(v, ".detail .name");
  await step(v, "Gõ `thanh toan` (288 spec khớp), Enter hai lần.", [
    ["Vài trăm kết quả: vẫn theo thư mục `cha/con`, thư mục tự mở tới spec khớp", counts.startsWith("288 of") && closedFolders >= 1 && shownSpecs > 0, `${counts}; ${closedFolders} folders, ${shownSpecs} specs in view`],
    ["Enter chọn một kết quả và đưa vào giữa khung nhìn; Enter nữa sang kết quả kế", /thanh toán/i.test(first) && /thanh toán/i.test(second) && second !== first && (await inView(".node.sel")), `${first} → ${second}`],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "tim-nhieu");

  await page.fill(".search", "");
  const quick = await count(".tagbar .tags .tag");
  await page.click(".tagfind");
  const listed = await count(".tagmenu .opt");
  const menuNote = await text(v, ".tagmenu");
  await page.keyboard.type("tc-4321");
  const offeredTags = await page.locator(".tagmenu .opt .name").allTextContents();
  t0 = Date.now();
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.querySelector(".counts").textContent.startsWith("1 of"));
  const tagMs = Date.now() - t0;
  counts = await text(v, ".counts");
  const tagged = await page.locator(".node.scenario text").allTextContents();
  const chosen = await page.locator(".tagbar .tags .tag.on").allTextContents();
  await step(v, `Xoá ô tìm. Dự án có ${huge.scenarios + 46} tag (mỗi scenario một mã TC). Bấm vào ô chọn tag, gõ \`tc-4321\`, Enter.`, [
    ["Thanh tag gọn một hàng: 12 tag dùng nhiều nhất để bấm nhanh", quick === 12, `${quick} chips`],
    ["Bấm vào ô là danh sách tag mở ra (200 dòng đầu, ghi còn bao nhiêu)", listed === 200 && /7046 more/.test(menuNote), `${listed} rows`],
    ["Gõ là danh sách thu lại: TC-4321 đứng đầu", offeredTags[0] === "TC-4321" && offeredTags.length < 20, offeredTags.slice(0, 3).join(" | ")],
    ["Enter chọn tag: tag hiện trên thanh với dấu ×, ô gõ trống để chọn tiếp", chosen.length === 1 && chosen[0].startsWith("TC-4321") && (await page.inputValue(".tagfind")) === "", chosen.join(" | ")],
    ["Bản đồ còn đúng 1 spec / 1 scenario có tag đó, mở sẵn", counts.startsWith("1 of") && counts.includes("· 1 of") && tagged.length === 1, `${counts}; ${tagged.join(" | ")}`],
    ["Lọc xong trong dưới 1 giây", tagMs < 1000, `${tagMs} ms`],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "nhieu-tag");
  await page.keyboard.press("Escape");
  await page.click(".tagbar .btn.clear");
  await page.click('[data-act="export"]');
  await page.click('[data-export="svg"]');
  await page.waitForFunction(() => document.querySelector(".exportnote")?.textContent.includes(".svg"));
  const svgText = Object.entries(v.files).find(([name]) => name.endsWith(".svg"))?.[1].toString("utf8") ?? "";
  await step(v, "Xoá ô tìm, **Export ▾ → SVG**.", [
    ["Ảnh xuất ra có đủ node đang hiện (không chỉ phần đang vẽ), chữ đúng dấu", (svgText.match(/<text/g) ?? []).length >= 7 && !/[̀-ͯ]/.test(svgText), `${(svgText.match(/<text/g) ?? []).length} texts`],
  ]);
  await v.close();

  const tagProject = bigProject(240, 110);
  v = await openPage(browser, { view: "mindmap", project: tagProject, width: 1400, height: 600 });
  await v.page.waitForSelector(".node.folder, .node.spec");
  scenario("M9", "Dự án có hơn 100 tag", "Thấy ngay các tag dùng nhiều; cần thì xem hết hoặc gõ tìm; thanh tag không chiếm chỗ của bản đồ.");
  const p9 = v.page;
  const bar = () => p9.evaluate(() => ({ chips: document.querySelectorAll(".tagbar .tags .tag").length, on: [...document.querySelectorAll(".tagbar .tags .tag.on")].map((e) => e.textContent), height: Math.round(document.querySelector(".tagbar").getBoundingClientRect().height), map: Math.round(document.querySelector("svg.map").getBoundingClientRect().height), seg: document.querySelectorAll(".tagbar .seg").length }));
  const few = await bar();
  await step(v, "Mở mindmap của dự án 240 spec, 110 tag.", [
    ["Thanh tag một hàng: ô `Choose among 110 tags…` và 12 tag dùng nhiều nhất", few.chips === 12 && (await p9.getAttribute(".tagfind", "placeholder")).includes("110") && few.height <= 40, JSON.stringify(few)],
    ["Chưa chọn tag nào thì không có công tắc Any/All", few.seg === 0, String(few.seg)],
  ], "100-tag");
  await p9.click(".tagfind");
  const rows = await p9.locator(".tagmenu .opt").count();
  await step(v, "Bấm vào ô chọn tag.", [
    ["Danh sách đủ 110 tag mở ra ngay dưới ô, mỗi dòng ghi số scenario; bản đồ vẫn thấy phía sau", rows === 110 && (await p9.locator(".tagmenu .opt .n").first().textContent()) === "320", `${rows} rows`],
  ], "100-tag-danh-sach");
  await p9.keyboard.type("nhom-7");
  const narrowed = await p9.locator(".tagmenu .opt .name").allTextContents();
  await p9.keyboard.press("ArrowDown");
  const secondRow = await p9.locator(".tagmenu .opt.cur .name").textContent();
  await p9.keyboard.press("Enter");
  await p9.keyboard.type("smoke");
  await p9.keyboard.press("Enter");
  const two = await bar();
  const anyCounts = await text(v, ".counts");
  const stillOpen = await p9.locator(".tagmenu").count();
  await step(v, "Gõ `nhom-7` (không dấu), ↓, Enter; gõ tiếp `smoke`, Enter.", [
    ["Gõ không dấu vẫn ra: `nhóm-7` đứng đầu, rồi `nhóm-70`…`nhóm-79`", narrowed[0] === "nhóm-7" && narrowed.length === 11, narrowed.join(" ")],
    ["↓ rồi Enter chọn dòng thứ hai; danh sách vẫn mở, tay không rời bàn phím", two.on.some((c) => c.startsWith(secondRow)) && stillOpen === 1, `${secondRow}; ${two.on.join(" | ")}`],
    ["Hai tag đã chọn nằm trên thanh với dấu ×; có hai tag thì công tắc Any/All mới hiện", two.on.length === 2 && two.on.every((c) => c.endsWith("×")) && two.seg === 1, two.on.join(" | ")],
    ["Bản đồ lọc theo một trong hai tag; kết quả mở sẵn tới spec", /^\d+ of 240/.test(anyCounts) && !anyCounts.startsWith("240") && (await p9.locator(".node.spec").count()) > 0, anyCounts],
  ], "100-tag-chon");
  await p9.keyboard.press("Escape");
  await p9.click(".tagbar .seg button:has-text('All')");
  const allCounts = await text(v, ".counts");
  await p9.locator(".tagbar .tags .tag.on").first().click();
  const one = await bar();
  const specAt = await p9.evaluate(() => {
    const view = document.querySelector("svg.map").getBoundingClientRect();
    for (const el of document.querySelectorAll(".node.spec rect.box")) {
      const r = el.getBoundingClientRect();
      if (r.left > view.left && r.right < view.right && r.top > view.top + 10 && r.bottom < view.bottom - 40) return [r.left + 20, r.top + r.height / 2];
    }
    return null;
  });
  await p9.mouse.click(specAt[0], specAt[1]);
  await p9.locator(".detail .tag:not(.on)").first().click();
  const fromNode = await bar();
  await step(v, "Esc, bấm **All**; bấm × trên một tag; rồi bấm một spec và bấm tag của nó ở thanh chi tiết.", [
    ["All: chỉ còn scenario có cả hai tag (ít hơn Any)", Number(allCounts.split(" ")[0]) < Number(anyCounts.split(" ")[0]), `${anyCounts} → ${allCounts}`],
    ["× bỏ tag đó khỏi bộ lọc, các tag khác đứng yên", one.on.length === 1, one.on.join(" | ")],
    ["Bấm tag ở thanh chi tiết của node thêm tag đó vào bộ lọc", fromNode.on.length !== one.on.length, fromNode.on.join(" | ")],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "100-tag-all");
  await v.close();
  fs.rmSync(tagProject, { recursive: true, force: true });

  const file = "specs/thanh-toan/pho-bien/s00.spec";
  v = await openPage(browser, { view: "preview", project: huge.dir, editor: file, width: 640, height: 500 });
  await v.page.waitForSelector(".scenario");
  const shownText = await v.page.evaluate(() => document.getElementById("root").innerText);
  const raw = fs.readFileSync(path.join(huge.dir, file), "utf8");
  scenario("P13", "Preview của spec có tên gõ kiểu macOS (dấu rời)", "Tiêu đề và tên scenario hiện đúng dấu tiếng Việt như trong editor.");
  await step(v, `Mở preview của \`${file}\`.`, [
    ["File trên đĩa dùng dấu rời (NFD)", /[̀-ͯ]/.test(raw), ""],
    ["Preview hiện 'Kiểm tra danh sách Phổ biến Thanh toán 1' bằng chữ dựng sẵn, không còn dấu rời", shownText.includes("Kiểm tra danh sách Phổ biến Thanh toán 1") && !/[̀-ͯ]/.test(shownText), shownText.slice(0, 80)],
    ["Không có lỗi script", v.errors.length === 0, v.errors.join("; ")],
  ], "dau-tieng-viet");
  await v.close();
  fs.rmSync(huge.dir, { recursive: true, force: true });
}

(async () => {
  fs.rmSync(OUT, { recursive: true, force: true });
  fs.mkdirSync(OUT, { recursive: true });
  const browser = await chromium.launch();
  const only = process.env.ONLY; // one part, while working on it: the report is then partial
  if (!only) await modes(browser);
  if (!only) await preview(browser);
  if (!only || only === "beside") await beside(browser);
  if (!only || only === "wide") await wideData(browser);
  if (!only) await mindmap(browser);
  if (!only || only === "large") await large(browser);
  await browser.close();

  const total = report.reduce((n, s) => n + s.steps.reduce((m, st) => m + st.results.length, 0), 0);
  let md = "# Bằng chứng kiểm thử trực quan: chế độ Code/Preview, Preview và Mind Map\n\n";
  md += "Sinh tự động bởi `node tools/visual/run.js`. Mỗi mục là một kịch bản người dùng: kỳ vọng → thao tác → điều kiểm tra được trên màn hình → ảnh chụp sau thao tác.\n\n";
  md += "**Phạm vi:** trang thật (`web/`) + code thật của plugin (`examples/bridge.rs` gọi `Gauge::handle`) trên dự án mẫu `tools/visual/shop`, chạy trong Chromium. **Không phải** OpenIDEA: phần IDE (khung sandbox, mở file, khởi chạy `gauge`) được thay bằng mock host của SDK, nên dòng \"Plugin gọi …\" là lệnh plugin yêu cầu IDE thực hiện, không phải kết quả chạy `gauge` thật.\n\n";
  md += `**Kết quả:** ${total - failed}/${total} điều kiểm tra đạt.\n\n`;
  for (const s of report) {
    md += `## ${s.id}. ${s.title}\n\n*Kỳ vọng của người dùng:* ${s.want}\n\n`;
    s.steps.forEach((st, i) => {
      md += `${i + 1}. **Thao tác:** ${st.does}\n`;
      for (const r of st.results) md += `   - ${r.ok ? "✅" : "❌"} ${r.what}${r.ok ? "" : ` — thực tế: \`${r.got}\``}\n`;
      if (st.image) md += `\n   ![${s.id} bước ${i + 1}](${st.image})\n`;
      md += "\n";
    });
  }
  fs.writeFileSync(path.join(OUT, "README.md"), md);
  console.log(`\n${total - failed}/${total} checks passed → docs/evidence/README.md`);
  process.exit(failed ? 1 : 0);
})();
