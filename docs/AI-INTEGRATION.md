# Tích hợp AI cho NexOffice — đọc/sửa tài liệu đang mở qua MCP

> Trạng thái: ĐÃ DUYỆT HƯỚNG (giai đoạn hoá), đang triển khai Giai đoạn 1.
> Quyết định chốt bởi người dùng: (1) đi theo cả hai giai đoạn — MCP cho agent ngoài trước,
> panel AI nhúng sau; (2) panel chat để sau khi đường lệnh ổn định. Tài liệu này là nguồn
> phương hướng duy nhất — cập nhật mục "Tiến độ" mỗi khi xong một lát việc, tránh mất dấu.

## 1. Bối cảnh và quyết định

Mục tiêu: cắm AI vào NexOffice để **hỏi đáp và chỉnh sửa trực tiếp trong Word/PDF/Excel/Deck**
đang mở, theo mẫu panel agent trong ảnh tham chiếu (WPS + Codex điều khiển qua MCP).

Quyết định kiến trúc then chốt, dựa trên hiện trạng hơn là sở thích:

- **Không nhúng AI API đám mây vào tiến trình GUI ở giai đoạn đầu.** Hard rule hiện tại cấm
  outbound network; nhúng API trực tiếp cũng phải quản lý API key, streaming và gửi nội dung
  tài liệu ra ngoài máy (rủi ro riêng tư lớn). Việc này chỉ cân nhắc ở Giai đoạn 3 kèm quyết
  định nới rule riêng của người dùng.
- **Đi theo hướng agent ngoài qua MCP** — đúng mẫu trong ảnh: agent (Codex/Claude/opencode)
  chạy ngoài, nối vào `nexoffice-cli` (MCP server stdio sẵn có), điều khiển tài liệu đang mở
  trong cửa sổ GUI. App không tự gọi mạng; mọi thao tác qua guard thư mục + nhật ký sẵn có.

## 2. Hiện trạng có sẵn (bằng chứng)

- `apps/nexoffice-cli/src/mcp.rs`: MCP server hợp nhất, chứa engine headless đủ 4 app với
  tiền tố `sheet.*` / `deck.*` / `word.*` / `pdf.*`, cổng thống nhất `call_tool` kèm
  `enforce_tool_roots` (chặn đọc/ghi ngoài root) và nhật ký thao tác JSONL
  (`append_op_log`, công tắc `mcp_op_log` trong Settings + cờ `--op-log`/`--no-op-log`).
- `host.open_in_app`: CLI gửi đường dẫn qua Named Pipe tới cửa sổ GUI đang chạy (một chiều).
- Trait `NexDocumentModule` (`crates/nexoffice-host/src/lib.rs`): đã có `kind/title/is_dirty/
  file_path/save/save_as/export_pdf/set_theme/set_language` với mẫu method mặc định trả
  `Failed` — thêm method mới theo cùng mẫu này không phá adapter chưa hiện thực hoá.
- Bốn adapter đã chứng minh mẫu gọi lệnh upstream không dialog:
  Sheet `file.exportPdf`, Word `file.exportPdf`, Deck `file.export` (patch ngoài phạm vi này).
- Pipe hiện tại (`apps/nexoffice/src/single_instance.rs`): GUI nhận lệnh mở file từ tiến
  trình thứ hai trong vòng lặp logic — điểm nối tự nhiên cho lệnh hai chiều.

Khoảng trống so với mẫu tham chiếu: agent chưa đọc được **trạng thái tài liệu đang mở trong
GUI** (chỉ đọc file trên đĩa headless), và chưa sửa được trực tiếp trên cửa sổ đang mở.

## 3. Lộ trình

### Giai đoạn 1 — Đọc tài liệu đang mở qua MCP

1. **Trait:** thêm `fn document_text_hint(&self) -> Option<String>` (mặc định `None`):
   - Word: text vùng đang chọn hoặc đầu tài liệu.
   - Sheet: giá trị vùng đang chọn dạng TSV (giới hạn ô/dòng).
   - Deck: text của các shape trên slide hiện tại.
   - PDF: text layer trang hiện tại.
   Tất cả giới hạn độ dài (mục tiêu ~8.000 ký tự) vì dùng làm ngữ cảnh cho agent.
2. **Pipe hai chiều:** mỗi lệnh là một kết nối Named Pipe ngắn: CLI ghi một dòng lệnh
   `CMD\t<method>` (kèm trường đã escape khi cần tham số), GUI xử lý trong logic loop
   và trả một dòng phản hồi `OK\t…`/`ERR\t…` trên cùng kết nối. Server chờ tối đa 10 giây
   rồi trả `ERR\tgui_timeout`; CLI báo lỗi rõ ràng khi GUI chưa chạy. Tách tầng xử lý lệnh
   khỏi transport để test bằng dữ liệu thuần.
   - **Truy xuất theo tìm kiếm, không đọc hết tài liệu:** tài liệu dài không bao giờ nạp
     nguyên vào ngữ cảnh. Agent đi theo thứ tự: (a) `host.active_outline` xem cấu trúc
     (tiêu đề Word, tên sheet + vùng dùng, tiêu đề slide, số trang PDF); (b)
     `host.search_active(query)` tìm theo từ khóa trên dữ liệu có cấu trúc của từng app,
     trả tối đa ~20 kết quả kèm vị trí + trích đoạn ngắn; (c) `host.read_active` chỉ đọc
     vùng đang chọn/hiện tại trước, cắt đầu tài liệu chỉ là phương án cuối. Chi phí ngữ
     cảnh tỉ lệ theo số hit, không tỉ lệ theo dung lượng tài liệu.
3. **Tool MCP mới:** `host.active_document` (loại/tab/tiêu đề/đường dẫn/dirty của tài liệu
   đang mở) và `host.read_active` (text hint theo mục 1). Nhật ký sẵn có tự ghi nhận.

Nghiệm thu: agent nối vào CLI đọc được đúng nội dung đang mở trong GUI (kể cả tài liệu
chưa lưu, theo vùng chọn), lỗi timeout/GUI-tắt hiển thị rõ, test host xanh.

### Giai đoạn 2 — Sửa trực tiếp trên tài liệu đang mở

4. Tool `host.apply_edit` qua pipe, thao tác theo từng loại (Word: thay text vùng chọn/đoạn;
   Sheet: ghi giá trị vùng dạng 2D; Deck: sửa text shape theo chỉ số; PDF: thêm highlight
   trên trang hiện tại). Mọi sửa đi qua đường edit sẵn có của từng module nên **undo được
   bằng Ctrl+Z của chính app đó**; GUI luôn là nguồn sự thật, không ghi file sau lưng.
5. Giới hạn payload + vẫn qua guard root và nhật ký như các tool khác.

Nghiệm thu: agent sửa được một đoạn Word/một vùng Sheet/một shape Deck/một highlight PDF
trên cửa sổ đang mở, undo khôi phục đúng, nhật ký kiểm duyệt được từng lệnh.

### Giai đoạn 3 — Panel chat nhúng trong GUI (CỬA NGÕ QUIẾT ĐỊNH RIÊNG)

6. Panel phải kiểu Codex dùng chung `Palette` của host (tự đồng bộ sáng/tối), danh sách
   tool call và ô nhập prompt nối vào đường lệnh giai đoạn 1–2.
7. Backend của panel (gọi ngược MCP nội bộ hay AI API đám mây, quản lý API key) **chỉ chốt
   khi người dùng chính thức nới hard rule cấm outbound** cho tính năng này. Không thuộc
   phạm vi đợt đầu.

## 4. Nguyên tắc xuyên suốt

- Agent sửa như người dùng sửa: qua đường edit của module, undo được, dirty đúng trạng thái.
- Không lấy nội dung tài liệu ra ngoài máy ở giai đoạn 1–2 (chỉ qua pipe cục bộ).
- Mọi lệnh qua MCP đều qua guard root + nhật ký; lệnh sửa phải phân biệt rõ với lệnh đọc.
- Adapter nào chưa hiện thực hoá được thì trait mặc định `None`/`Failed` kèm thông báo rõ —
  không giả vờ thành công.

## 5. Rủi ro chính

- API đọc text của từng upstream khác nhau về độ sâu (Deck shape text, PDF text layer theo
  trang): có thể cần patch upstream nhỏ qua hàng đợi `patches/` cho từng adapter.
- Pipe đồng bộ vào GUI thread: khi GUI bận (mở file nặng), lệnh đọc có thể chậm — timeout +
  lỗi rõ ràng, không treo CLI.
- Ngữ cảnh dài: text hint phải giới hạn cứng, nếu không agent tốn token và chậm.

## 6. Tiến độ

- [x] Chốt hướng: MCP trước, panel sau; panel không làm đợt đầu.
- [x] Nhật ký thao tác MCP + công tắc tắt (đã push `161b85c`).
- [x] Xuất PDF một chạm từ Command Palette (đã push `7633afb`).
- [~] Giai đoạn 1: pipe hai chiều + `host.active_document`/`host.read_active` đã nối xong; `active_outline`/`search_active` (tìm theo đoạn, không đọc hết) đã chạy cho **Word và Sheet** (Sheet: text hint/full text theo từng hàng `A1=value` dưới đầu `[Sheet: name]`, outline theo sheet + vùng dùng, search theo giá trị ô). Còn thiếu cho Deck/PDF (API đọc text shape/text layer của từng upstream chưa có đường ngắn sạch từ adapter; có thể cần accessor nhỏ qua patch upstream).
- [ ] Giai đoạn 2: `host.apply_edit` trên tài liệu đang mở.
- [ ] Giai đoạn 3: panel chat nhúng (chờ quyết định nới rule outbound).

- [~] Giai đoạn 3 (làm trước theo quyết định của chủ dự án): panel trong GUI đã nối thật (không còn chỉ đọc): đọc được Word và Sheet, câu trả lời streaming từng đoạn, và đề xuất sửa/chèn Word chờ người dùng bấm Áp dụng — hoặc tự áp dụng ngay khi người dùng bật quyền "Tự động sửa tài liệu" trong Cài đặt AI (mặc định tắt; vẫn kiểm tra khớp đúng một chỗ, hoàn tác bằng Ctrl+Z, không tự lưu tệp). Chưa có: sửa Sheet, và đọc/sửa Deck/PDF.
