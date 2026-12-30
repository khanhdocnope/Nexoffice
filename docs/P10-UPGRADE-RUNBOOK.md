# P10 — Quy trình nâng cấp upstream (mô hình bản chép trong cây + patch áp lại được)

> Bối cảnh: `upstream/<app>` là bản chép trong cây (vendored), không phải submodule/branch
> `nexoffice/<tag>` như bản nháp cũ — quy trình rebase-theo-tag vì thế không áp dụng trực tiếp.
> Phần NexOffice đã sửa được xuất thành patch tích lũy áp lại được tại `patches/<app>-nex.patch`
> (kèm `patches/<app>-strip.txt` liệt kê các đường dẫn đã xoá khi vendoring), sinh tự động bằng
> `git diff` từ snapshot baseline `a331828` (đã đổi tên thư mục như `dce610e`) tới HEAD.
> Đã kiểm chứng 2026-12-28: cả 4 app — đặt lại snapshot baseline + xoá theo strip-list + áp
> `<app>-nex.patch` → cây `upstream/<app>` khớp chính xác HEAD (diff rỗng).

## 1. Nguồn gốc từng app (snapshot của record trong repo này)

| App | Thư mục | Repo gốc (storytold) | Phiên bản/tag chốt | Baseline trong repo | Patch tích lũy |
|---|---|---|---|---|---|
| Excel (GridCraft) | `upstream/excel` | GridCraft | `0.20.0` | `a331828:upstream/gridcraft` | `patches/excel-nex.patch` (+ `excel-strip.txt`, 148 đường dẫn) |
| Word (WordCraft) | `upstream/word` | WordCraft | `0.21.0` | `a331828:upstream/wordcraft` | `patches/word-nex.patch` (+ `word-strip.txt`, 174) |
| Deck (DeckCraft) | `upstream/powerpoint` | DeckCraft | `0.20.0` | `a331828:upstream/deckcraft` | `patches/powerpoint-nex.patch` (+ `powerpoint-strip.txt`, 128) |
| PDF (PdfCraft) | `upstream/pdf` | PdfCraft | `0.23.1` | `a331828:upstream/pdfcraft` | `patches/pdf-nex.patch` (+ `pdf-strip.txt`, 435) |

- Commit gốc phía storytold tương ứng từng tag chưa ghi trong repo (chỉ có số phiên bản theo
  `docs/PINS.md`); khi lấy snapshot mới phải ghi lại hash commit/tag vào bảng này cùng `docs/PINS.md`.
- `patches/NNN-*.md` (001–018) vẫn là ghi chú mô tả từng thay đổi `nex:`; file `.patch` tích lũy
  là bản áp lại được của toàn bộ phần đã sửa so với snapshot.

## 2. Quy trình nâng cấp một app

1. Lấy snapshot upstream mới đúng tag đã chốt (tải về máy, không để app tự tải).
2. Thay thế thư mục đích bằng snapshot mới, đặt tại đúng tên hiện tại (`upstream/excel`, …).
   Đặt `core.autocrlf=false` và `core.eol=lf` trong bản sao làm việc: một số snapshot có
   `.gitattributes` (`* text=auto`, ví dụ WordCraft) khiến checkout trên Windows ép CRLF.
3. Xoá các đường dẫn trong `patches/<app>-strip.txt` (bỏ qua đường dẫn không còn tồn tại —
   upstream mới có thể đã đổi cấu trúc, đây là điểm cần rà soát thủ công).
4. Áp patch: `git apply --ignore-whitespace patches/<app>-nex.patch`
   (`--ignore-whitespace` chỉ dùng khi snapshot bị ép CRLF; bỏ qua nếu không cần).
5. Xung đột (nếu có): giải quyết theo từng thay đổi `nex:` được mô tả trong `patches/NNN-*.md`
   tương ứng; không đổi hành vi ngoài phạm vi patch.
6. Cập nhật `docs/PINS.md` (phiên bản/tag + hash commit gốc mới) trong cùng PR nâng cấp;
   không chạy `cargo update`, không tự ý đổi `rev` — việc đó cần PR riêng theo `AGENTS.md`.
7. Kiểm chứng: `python3 scripts/check_deps_drift.py Cargo.lock`, `cargo deny check`, chạy test
   (CI `windows-check`/`windows-test` là cổng chính), cập nhật bảng mục 1 ở trên.

## 3. Sinh lại patch sau khi sửa upstream

Từ một bản sao repo, tạo commit baseline đã đổi tên (chỉ dùng để sinh patch, không push):

```text
git clone <repo> trial && cd trial
git checkout a331828
git mv upstream/gridcraft upstream/excel
git mv upstream/wordcraft upstream/word
git mv upstream/deckcraft upstream/powerpoint
git mv upstream/pdfcraft upstream/pdf
git commit -m "baseline renamed (patch generation only)"   # ghi lại hash R
git diff --binary --diff-filter=AMRT R main -- upstream/<app> > patches/<app>-nex.patch
git diff --name-only --diff-filter=D R main -- upstream/<app> > patches/<app>-strip.txt
```

Lưu ý chạy lệnh xuất patch bằng `cmd /c "… > file"` trên Windows để giữ nguyên byte UTF-8
(tránh `>` của PowerShell 5.1 ghi UTF-16).
