---
name: nexoffice-mcp
description: Điều khiển NexOffice bằng MCP — đọc/tìm nội dung tài liệu đang mở trong GUI và kiểm tra nhật ký thao tác agent. Dùng khi cần agent đọc bảng Excel, đoạn văn Word, slide PowerPoint hoặc trang PDF trong cửa sổ NexOffice đang chạy.
---

# NexOffice MCP

`nexoffice-cli mcp` là MCP server stdio hợp nhất cho NexOffice: engine headless đủ 4 app
với tiền tố `sheet.*` / `deck.*` / `word.*` / `pdf.*`, cộng các tool `host.*` thao tác với
cửa sổ GUI đang chạy qua Named Pipe cục bộ (không kết nối mạng).

## Khởi chạy

```
nexoffice-cli mcp --automation-read-root <DIR> --automation-write-root <DIR> [--pipe <NAME>] [--op-log <FILE> | --no-op-log]
```

- `--automation-read-root` và `--automation-write-root` là **bắt buộc**: mọi đường dẫn
  đọc/ghi ngoài hai thư mục này đều bị từ chối ở cổng chung lẫn từng engine.
- `--op-log <FILE>`: ghi nhật ký vào đúng file này. `--no-op-log`: tắt ghi nhật ký.
  Không truyền cờ nào: tôn trọng công tắc "Nhật ký thao tác agent (MCP)" trong
  Settings → Tools của GUI; mặc định ghi vào `<write-root>/nexoffice-mcp-log.jsonl`.

## Nguyên tắc làm việc

1. **Khám phá trước:** luôn gọi `tools/list` để biết toàn bộ tool hiện có thay vì đoán tên.
   Tool của engine upstream có thể đổi theo phiên bản ghim trong `docs/PINS.md`.
2. **Đọc theo cấu trúc, không nạp toàn văn:** tài liệu dài không bao giờ đưa nguyên vào
   ngữ cảnh. Đi theo thứ tự: `host.active_outline` (định hướng) → `host.search_active`
   (tìm theo từ khóa, trả trích đoạn ngắn kèm vị trí) → chỉ đọc đoạn trúng. `host.read_active`
   là phương án cuối (đầu tài liệu, tối đa 8.000 ký tự).
3. **Mọi thao tác đều có nhật ký:** mỗi tool call ghi một dòng JSONL gồm `ts`, `tool`,
   `ok` và các đường dẫn liên quan — không chứa nội dung tài liệu. Nghi ngờ lệnh nào đã
   chạy thì đối chiếu nhật ký trước khi kết luận.
4. **Không ghi ngoài roots:** nếu cần đọc/ghi path ngoài hai root đã khai báo lúc khởi chạy,
   dừng lại và báo người dùng — đừng vòng qua bằng đường dẫn tương đối hay symlink.

## Tool `host.*` (thao tác với cửa sổ GUI đang chạy)

| Tool | Tham số | Trả về |
|---|---|---|
| `host.roots` | — | `read_root`, `write_root`, `pipe` hiện tại |
| `host.open_in_app` | `path` (trong read root) | Mở file vào cửa sổ NexOffice đang chạy |
| `host.active_document` | — | `kind`, `title`, `path`, `dirty` của tab đang hoạt động |
| `host.read_active` | — | Text rút gọn của tài liệu đang mở (đã giới hạn độ dài) |
| `host.active_outline` | — | Phác thảo cấu trúc (đoạn văn đầu/slide/trang) |
| `host.search_active` | `query` | Các hit gồm vị trí + trích đoạn ngắn quanh từ khóa |

Lưu ý mức hỗ trợ hiện tại: `read_active`/`active_outline`/`search_active` mới chạy cho
**Word** (tìm theo đoạn văn thân bài). Module khác trả lỗi `no_active_text` /
`no_outline` / `no_match` — khi gặp các lỗi này, chuyển sang tool headless theo tiền tố
tương ứng (`word.*`, `sheet.*`, `deck.*`, `pdf.*` sau khi `tools/list`) thay vì lặp lại
cùng lệnh. GUI chưa chạy sẽ trả lỗi kết nối pipe rõ ràng; khi đó chỉ dùng đường headless.

## Kiểm tra nhật ký

Đọc file nhật ký (mặc định `<write-root>/nexoffice-mcp-log.jsonl`, hoặc đường dẫn đã truyền
cho `--op-log`) để xác nhận agent đã chạy những lệnh nào, trên file nào, thành công hay lỗi.
Một dòng là một JSON object: `{"ts": <unix giây>, "tool": "<tên>", "ok": true|false,
"paths": ["…"]}`.

## Giới hạn đã biết

- Chưa có lệnh sửa trực tiếp trên tài liệu đang mở trong GUI (giai đoạn 2 của
  `docs/AI-INTEGRATION.md`); sửa tài liệu hiện qua tool headless của từng engine.
- Text trả về từ GUI bị giới hạn độ dài; tìm kiếm theo từ khóa là cách chính để xử lý
  tài liệu dài.
