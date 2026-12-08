# CR-013 — Chạy theo thư mục cho quy trình dynamic (mở lại WF-050)

| Thuộc tính | Giá trị |
|---|---|
| Trạng thái | `PROPOSED` 08/12/2026 — chờ chủ dự án chốt Q-1…Q-4 |
| Hiện trạng 08/12/2026 | **Khác hướng đi, để riêng**: đưa lại `trigger.folder` mà CR-005 Q-1 đã gỡ. Chỉ mở lại khi chủ dự án chốt Q-1…Q-4. Xem [README](README.md). |
| Sửa đổi nếu duyệt | CR-005 Q-1 (đưa lại `trigger.folder`); `audit-workflow-spec.md` §node `trigger.folder`, WF-FR-005; WF-050 |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR, golden fixtures |

## 1. Yêu cầu

Chủ dự án (08/12/2026): làm WF-050 — chạy quy trình khi thư mục đã chọn có đủ cặp tệp cùng ngày `d.m.yy` (WF-Q3).

## 2. Vì sao chưa làm được

- WF-050 viết cho quy trình cố định cũ: tệp `BAO CAO CUOI NGAY d.m.yy` → `source.daily_report`, `HOA DON NGAY d.m.yy` → `source.invoice_detail`.
- CR-005 Q-1 (đã duyệt) **gỡ** cả `trigger.folder` lẫn hai bước đó. Quy trình giờ chỉ có bước "Tệp Excel" do người dùng khai báo, không có tên tệp nào gắn sẵn.
- CR-005 Q-2 bỏ "Đang dùng": chạy theo thư mục thì không biết chạy **phiên bản nào**.

→ Làm WF-050 là đổi quyết định đã duyệt (`AGENTS.md` §12), nên cần chốt trước.

## 3. Câu hỏi cần chốt

| # | Câu hỏi | Đề xuất | Trả lời |
|---|---|---|---|
| Q-1 | Đưa lại bước `trigger.folder` ("Theo thư mục") vào danh mục? | Có, đặt cạnh "Bấm chạy"; một quy trình có thể có cả hai | |
| Q-2 | Tệp nào vào bước "Tệp Excel" nào? | Mỗi bước "Tệp Excel" có thêm **mẫu tên tệp**, ví dụ `BAO CAO CUOI NGAY {ngày}`; `{ngày}` = `d.m.yy`. Chỉ chạy khi mọi bước đều có đúng một tệp cùng ngày; thiếu hoặc thừa tệp → ghi lý do, không chạy | |
| Q-3 | Chạy phiên bản nào? | Phiên bản **mới nhất đã lưu** lúc tìm thấy cặp tệp; lần chạy ghi rõ phiên bản (như CR-005 Q-2) | |
| Q-4 | Theo dõi bằng gì? | Quét thư mục mỗi 60 giây khi app mở (không thêm thư viện). Thư mục chọn qua hộp chọn thư mục; chỉ đọc thư mục đó (quyền Tauri giới hạn đúng thư mục) | |

Giữ nguyên từ WF-FR-005: cùng cặp SHA-256 không chạy hai lần; app tắt thì không chạy, mở lại **không chạy bù** các ngày đã qua trừ khi người dùng bấm.

## 4. Task nếu duyệt

| ID | Việc | Nghiệm thu |
|---|---|---|
| WF-050a | Bước "Theo thư mục" + mẫu tên tệp ở "Tệp Excel"; kiểm tra lúc lưu (mẫu phải có `{ngày}`, không trùng giữa các bước) | Test Rust cho ghép tệp: đủ / thiếu / thừa / sai ngày / ngày không hợp lệ |
| WF-050b | Bảng ghi cặp tệp đã chạy (chỉ thêm), chặn chạy lại cùng cặp SHA-256 | Test: lần quét thứ hai không tạo lần chạy |
| WF-050c | Quét thư mục khi app mở; quyền Tauri chỉ thư mục đã chọn; giao diện chọn / bỏ thư mục | Smoke test IPC + e2e preview |

Khoảng trống liên quan: G-2 (kết quả vẫn chỉ là cảnh báo).
